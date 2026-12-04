//! Bounded transport commands for manual and real-time stepping.

use std::collections::VecDeque;

/// Transport command accepted by an [`crate::EngineContext`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TransportCommand {
    /// Start or resume playback.
    Play,
    /// Freeze transport and APU state at the next processed frame boundary.
    Pause,
    /// Pause and reset transport to the timeline start.
    Stop,
    /// Seek to an absolute CPU cycle.
    Seek {
        /// Absolute CPU cycle destination.
        cycle: u64,
        /// Seek policy.
        policy: crate::context::SeekPolicy,
    },
    /// Enable/disable timeline looping.
    SetLoop {
        /// Requested loop state.
        enabled: bool,
    },
    /// Immediately fill output with silence and suspend processing.
    PanicSilence,
}

/// Source of fixed-size transport commands.
pub trait CommandSource {
    /// Pop one command, or return `None` when empty.
    fn pop_command(&mut self) -> Option<TransportCommand>;
}

/// Empty command source for offline/manual rendering.
#[derive(Debug, Default, Clone, Copy)]
pub struct NullCommandSource;

impl CommandSource for NullCommandSource {
    fn pop_command(&mut self) -> Option<TransportCommand> {
        None
    }
}

/// Fixed-capacity command queue.
#[derive(Debug, Clone)]
pub struct CommandQueue {
    commands: VecDeque<TransportCommand>,
    capacity: usize,
}

impl CommandQueue {
    /// Create a queue with a fixed capacity.
    pub fn new(capacity: usize) -> Self {
        let capacity = capacity.max(1);
        Self {
            commands: VecDeque::with_capacity(capacity),
            capacity,
        }
    }

    /// Push one command. Returns `false` when full; never grows.
    pub fn push(&mut self, command: TransportCommand) -> bool {
        if self.commands.len() >= self.capacity {
            return false;
        }
        self.commands.push_back(command);
        true
    }

    /// Current queue length.
    pub fn len(&self) -> usize {
        self.commands.len()
    }

    /// Whether the queue is empty.
    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    /// Fixed capacity.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Remove all pending commands.
    pub fn clear(&mut self) {
        self.commands.clear();
    }
}

impl CommandSource for CommandQueue {
    fn pop_command(&mut self) -> Option<TransportCommand> {
        self.commands.pop_front()
    }
}

#[cfg(test)]
mod tests {
    use super::{CommandQueue, CommandSource, TransportCommand};

    #[test]
    fn queue_is_bounded_and_preserves_order() {
        let mut queue = CommandQueue::new(2);
        assert!(queue.push(TransportCommand::Play));
        assert!(queue.push(TransportCommand::Pause));
        assert!(!queue.push(TransportCommand::Stop));
        assert_eq!(queue.len(), 2);
        assert_eq!(queue.pop_command(), Some(TransportCommand::Play));
        assert_eq!(queue.pop_command(), Some(TransportCommand::Pause));
        assert_eq!(queue.pop_command(), None);
    }
}
