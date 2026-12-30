//! Lock-free, allocation-free runtime audio monitor publication state.
//!
//! A single audio callback writer publishes one coherent snapshot per callback;
//! control/UI readers race with that writer through a bounded seqlock read.
//! Control-side invalidation runs only after the old stream has been stopped,
//! so no callback writer is active when the epoch is bumped.

use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering};

use nes_engine::{ChannelLevels, MonitorSnapshot};

const READ_RETRIES: usize = 4;

/// Preallocated monitor publication state retained across stream lifecycles.
pub(crate) struct MonitorState {
    sequence: AtomicU64,
    valid: AtomicU8,
    generation: AtomicU64,
    stream_epoch: AtomicU64,
    post_mix_peak: AtomicU32,
    post_mix_rms: AtomicU32,
    pulse1: AtomicU32,
    pulse2: AtomicU32,
    triangle: AtomicU32,
    noise: AtomicU32,
    dmc: AtomicU32,
}

impl MonitorState {
    pub(crate) fn new() -> Self {
        Self {
            sequence: AtomicU64::new(0),
            valid: AtomicU8::new(0),
            generation: AtomicU64::new(0),
            stream_epoch: AtomicU64::new(0),
            post_mix_peak: AtomicU32::new(0),
            post_mix_rms: AtomicU32::new(0),
            pulse1: AtomicU32::new(0),
            pulse2: AtomicU32::new(0),
            triangle: AtomicU32::new(0),
            noise: AtomicU32::new(0),
            dmc: AtomicU32::new(0),
        }
    }

    /// Publish one coherent callback observation for the current stream epoch.
    ///
    /// The callback writer is the only concurrent writer; `generation` is the
    /// installed engine-context generation for this callback. The stream epoch
    /// is preserved so control-side invalidation remains authoritative.
    pub(crate) fn publish(
        &self,
        generation: u64,
        post_mix_peak: u16,
        post_mix_rms: u16,
        channel_levels: ChannelLevels,
    ) {
        let sequence = self.sequence.load(Ordering::SeqCst);
        debug_assert_eq!(sequence & 1, 0, "single callback writer sequence parity");
        self.sequence
            .store(sequence.wrapping_add(1), Ordering::SeqCst);
        self.valid.store(1, Ordering::SeqCst);
        self.generation.store(generation, Ordering::SeqCst);
        self.post_mix_peak
            .store(u32::from(post_mix_peak), Ordering::SeqCst);
        self.post_mix_rms
            .store(u32::from(post_mix_rms), Ordering::SeqCst);
        self.pulse1
            .store(u32::from(channel_levels.pulse1), Ordering::SeqCst);
        self.pulse2
            .store(u32::from(channel_levels.pulse2), Ordering::SeqCst);
        self.triangle
            .store(u32::from(channel_levels.triangle), Ordering::SeqCst);
        self.noise
            .store(u32::from(channel_levels.noise), Ordering::SeqCst);
        self.dmc
            .store(u32::from(channel_levels.dmc), Ordering::SeqCst);
        self.sequence
            .store(sequence.wrapping_add(2), Ordering::SeqCst);
    }

    /// Control-side invalidation after the old stream is stopped/dropped.
    ///
    /// Bumps the stream epoch, clears published levels, and marks the monitor
    /// invalid. No callback writer may be active concurrently.
    pub(crate) fn invalidate_and_clear(&self) {
        let sequence = self.sequence.load(Ordering::SeqCst);
        debug_assert_eq!(sequence & 1, 0, "control invalidation during writer");
        self.sequence
            .store(sequence.wrapping_add(1), Ordering::SeqCst);
        self.valid.store(0, Ordering::SeqCst);
        self.generation.store(0, Ordering::SeqCst);
        let next_epoch = self.stream_epoch.load(Ordering::SeqCst).saturating_add(1);
        self.stream_epoch.store(next_epoch, Ordering::SeqCst);
        self.post_mix_peak.store(0, Ordering::SeqCst);
        self.post_mix_rms.store(0, Ordering::SeqCst);
        self.pulse1.store(0, Ordering::SeqCst);
        self.pulse2.store(0, Ordering::SeqCst);
        self.triangle.store(0, Ordering::SeqCst);
        self.noise.store(0, Ordering::SeqCst);
        self.dmc.store(0, Ordering::SeqCst);
        self.sequence
            .store(sequence.wrapping_add(2), Ordering::SeqCst);
    }

    /// Current stream epoch, even when the published snapshot is invalid.
    pub(crate) fn stream_epoch(&self) -> u64 {
        self.stream_epoch.load(Ordering::SeqCst)
    }

    /// Read one coherent snapshot with a fixed bounded seqlock retry budget.
    ///
    /// Returns `None` when invalid, while a writer is active, or when the
    /// bounded coherent retry budget is exhausted.
    pub(crate) fn read(&self) -> Option<MonitorSnapshot> {
        for _ in 0..READ_RETRIES {
            let start = self.sequence.load(Ordering::SeqCst);
            if start & 1 != 0 {
                continue;
            }
            let valid = self.valid.load(Ordering::SeqCst) != 0;
            let generation = self.generation.load(Ordering::SeqCst);
            let stream_epoch = self.stream_epoch();
            let post_mix_peak = self.post_mix_peak.load(Ordering::SeqCst) as u16;
            let post_mix_rms = self.post_mix_rms.load(Ordering::SeqCst) as u16;
            let channel_levels = ChannelLevels {
                pulse1: self.pulse1.load(Ordering::SeqCst) as u16,
                pulse2: self.pulse2.load(Ordering::SeqCst) as u16,
                triangle: self.triangle.load(Ordering::SeqCst) as u16,
                noise: self.noise.load(Ordering::SeqCst) as u16,
                dmc: self.dmc.load(Ordering::SeqCst) as u16,
            };
            let end = self.sequence.load(Ordering::SeqCst);
            if start != end {
                continue;
            }
            if !valid {
                return None;
            }
            return Some(MonitorSnapshot {
                post_mix_peak,
                post_mix_rms,
                channel_levels,
                sequence: end,
                generation,
                stream_epoch,
                valid: true,
            });
        }
        None
    }
}

impl Default for MonitorState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::MonitorState;
    use nes_engine::{ChannelLevels, MonitorSnapshot};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    fn levels(pulse1: u16) -> ChannelLevels {
        ChannelLevels {
            pulse1,
            pulse2: 1,
            triangle: 2,
            noise: 3,
            dmc: 4,
        }
    }

    #[test]
    fn coherent_read_invalidate_and_epoch_lifecycle() {
        let monitor = MonitorState::new();
        assert_eq!(monitor.read(), None);
        assert_eq!(monitor.stream_epoch(), 0);

        monitor.publish(0, 100, 50, levels(1000));
        let first = monitor.read().expect("valid snapshot");
        assert_eq!(first.post_mix_peak, 100);
        assert_eq!(first.post_mix_rms, 50);
        assert_eq!(first.channel_levels, levels(1000));
        assert_eq!(first.generation, 0);
        assert_eq!(first.stream_epoch, 0);
        assert!(first.valid);
        assert_eq!(first.sequence, 2);

        monitor.publish(3, 200, 75, levels(2000));
        let second = monitor.read().expect("valid snapshot");
        assert_eq!(second.generation, 3);
        assert_eq!(second.channel_levels, levels(2000));
        assert_eq!(second.sequence, 4);
        assert!(second.sequence > first.sequence);

        monitor.invalidate_and_clear();
        assert_eq!(monitor.read(), None);
        assert_eq!(monitor.stream_epoch(), 1);

        // The next stream publishes valid data under the bumped epoch.
        monitor.publish(0, 0, 0, ChannelLevels::ZERO);
        let third = monitor.read().expect("valid new epoch snapshot");
        assert_eq!(third.stream_epoch, 1);
        assert_eq!(third.post_mix_peak, 0);
        assert_eq!(third.post_mix_rms, 0);
        assert_eq!(third.channel_levels, ChannelLevels::ZERO);
        assert!(third.valid);

        monitor.invalidate_and_clear();
        assert_eq!(monitor.stream_epoch(), 2);
        assert_eq!(monitor.read(), None);
    }

    #[test]
    fn reader_never_observes_mixed_fields_under_concurrent_publication() {
        let monitor = Arc::new(MonitorState::new());
        let stop = Arc::new(AtomicBool::new(false));
        let writer_monitor = monitor.clone();
        let writer_stop = stop.clone();
        let writer = std::thread::spawn(move || {
            let mut value = 0u64;
            while !writer_stop.load(Ordering::Relaxed) {
                value = value.wrapping_add(1);
                let level = (value & 0xFFFF) as u16;
                writer_monitor.publish(
                    value,
                    level,
                    level.wrapping_add(1),
                    ChannelLevels {
                        pulse1: level,
                        pulse2: level.wrapping_add(2),
                        triangle: level.wrapping_add(3),
                        noise: level.wrapping_add(4),
                        dmc: level.wrapping_add(5),
                    },
                );
            }
        });
        let deadline = Instant::now() + Duration::from_millis(100);
        let mut last_sequence = 0u64;
        let mut observed = 0u32;
        while Instant::now() < deadline {
            if let Some(snapshot) = monitor.read() {
                // Only generation is an independent u64; derive the matching
                // fields from it to verify coherent reads. `level` was low 16
                // bits of generation and wrapping additions expose torn reads.
                let level = (snapshot.generation & 0xFFFF) as u16;
                assert_eq!(snapshot.post_mix_peak, level);
                assert_eq!(snapshot.post_mix_rms, level.wrapping_add(1));
                assert_eq!(snapshot.channel_levels.pulse1, level);
                assert_eq!(snapshot.channel_levels.pulse2, level.wrapping_add(2));
                assert_eq!(snapshot.channel_levels.triangle, level.wrapping_add(3));
                assert_eq!(snapshot.channel_levels.noise, level.wrapping_add(4));
                assert_eq!(snapshot.channel_levels.dmc, level.wrapping_add(5));
                assert_eq!(snapshot.post_mix_peak, snapshot.channel_levels.pulse1);
                assert!(snapshot.sequence >= last_sequence);
                last_sequence = snapshot.sequence;
                observed += 1;
                if observed > 10_000 {
                    break;
                }
            }
        }
        stop.store(true, Ordering::Relaxed);
        writer.join().expect("writer joins");
        assert!(
            observed > 0,
            "reader observed at least one coherent snapshot"
        );
        let snapshot: Option<MonitorSnapshot> = monitor.read();
        assert!(snapshot.is_some());
    }
}
