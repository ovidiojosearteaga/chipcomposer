//! Bounded, owned background jobs for the Beta GUI.
//!
//! Each slot runs at most one worker thread at a time and keeps at most one
//! queued request (the newest replaces an older queued request). This bounds
//! thread creation and queue growth without introducing an async runtime or a
//! new dependency. Requests and results are owned values; workers never touch
//! mutable GUI state directly.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread::{self, JoinHandle};

/// Outcome of polling a background slot.
#[derive(Debug)]
pub(crate) enum SlotPoll<Res> {
    /// No completed result is available yet.
    Pending,
    /// One job completed with a result.
    Ready(Res),
    /// A job panicked or its worker disconnected without a result.
    Panicked,
}

struct InFlight<Res> {
    receiver: Receiver<Res>,
    handle: Option<JoinHandle<()>>,
}

/// Single-flight bounded background slot.
pub(crate) struct BackgroundSlot<Req, Res> {
    runner: Arc<dyn Fn(Req) -> Res + Send + Sync>,
    in_flight: Option<InFlight<Res>>,
    queued: Option<Req>,
    join_on_drop: bool,
    spawn_error: Option<String>,
}

impl<Req: Send + 'static, Res: Send + 'static> BackgroundSlot<Req, Res> {
    /// Create a slot with a fixed worker function.
    pub(crate) fn new(
        runner: impl Fn(Req) -> Res + Send + Sync + 'static,
        join_on_drop: bool,
    ) -> Self {
        Self {
            runner: Arc::new(runner),
            in_flight: None,
            queued: None,
            join_on_drop,
            spawn_error: None,
        }
    }

    /// Submit a request.
    ///
    /// If a job is already running, the request replaces any previously
    /// queued request but does not start a second worker thread. Returns
    /// `Ok(true)` when a worker was started immediately and `Ok(false)` when
    /// the request was queued behind an in-flight job.
    pub(crate) fn submit(&mut self, request: Req) -> Result<bool, String> {
        self.spawn_error = None;
        if self.in_flight.is_some() {
            self.queued = Some(request);
            return Ok(false);
        }
        self.start(request).map(|()| true)
    }

    fn start(&mut self, request: Req) -> Result<(), String> {
        let runner = Arc::clone(&self.runner);
        let (sender, receiver) = mpsc::channel();
        let handle = thread::Builder::new()
            .name("chipcomposer-gui-job".to_owned())
            .spawn(move || {
                let result = runner(request);
                let _ = sender.send(result);
            })
            .map_err(|error| error.to_string())?;
        self.in_flight = Some(InFlight {
            receiver,
            handle: Some(handle),
        });
        Ok(())
    }

    /// Poll for one completed result and start the next queued job, if any.
    pub(crate) fn poll(&mut self) -> SlotPoll<Res> {
        let Some(in_flight) = self.in_flight.as_ref() else {
            if self.spawn_error.take().is_some() {
                return SlotPoll::Panicked;
            }
            return SlotPoll::Pending;
        };
        match in_flight.receiver.try_recv() {
            Ok(result) => {
                self.finish_in_flight();
                self.pump();
                SlotPoll::Ready(result)
            }
            Err(TryRecvError::Empty) => SlotPoll::Pending,
            Err(TryRecvError::Disconnected) => {
                self.finish_in_flight();
                self.pump();
                SlotPoll::Panicked
            }
        }
    }

    fn finish_in_flight(&mut self) {
        if let Some(mut in_flight) = self.in_flight.take()
            && let Some(handle) = in_flight.handle.take()
        {
            let _ = handle.join();
        }
    }

    /// Start the newest queued request if no worker is currently running.
    pub(crate) fn pump(&mut self) {
        if self.in_flight.is_none()
            && let Some(request) = self.queued.take()
            && let Err(error) = self.start(request)
        {
            self.spawn_error = Some(error);
        }
    }

    /// Drop any queued request that has not started.
    pub(crate) fn cancel_queued(&mut self) {
        self.queued = None;
    }

    /// Whether a job is running or queued.
    pub(crate) fn is_busy(&self) -> bool {
        self.in_flight.is_some() || self.queued.is_some()
    }

    /// Whether a worker is currently running.
    pub(crate) fn has_in_flight(&self) -> bool {
        self.in_flight.is_some()
    }

    /// Deterministic test seam: inject a queued-job spawn failure.
    #[cfg(test)]
    pub(crate) fn set_spawn_error_for_test(&mut self, message: String) {
        self.spawn_error = Some(message);
    }
}

impl<Req, Res> Drop for BackgroundSlot<Req, Res> {
    fn drop(&mut self) {
        self.queued = None;
        if !self.join_on_drop {
            return;
        }
        if let Some(mut in_flight) = self.in_flight.take()
            && let Some(handle) = in_flight.handle.take()
        {
            let _ = handle.join();
        }
    }
}
