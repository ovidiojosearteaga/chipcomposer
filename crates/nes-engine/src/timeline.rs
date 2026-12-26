//! Manually constructed, immutable register-log timelines.
//!
//! Phase 2B does not yet compile domain songs. A [`Timeline`] is the frozen
//! operation log consumed by the engine/render context; domain compilation can
//! target the same representation in Phase 3.

use std::sync::Arc;

use nes_hardware::Region;
use sha2::{Digest, Sha256};

/// One APU operation in a timeline.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ApuOperation {
    /// Absolute CPU cycle for this operation.
    pub cpu_cycle: u64,
    /// Operation kind.
    pub kind: ApuOperationKind,
}

/// Supported operation kinds.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ApuOperationKind {
    /// Write one APU register.
    Write {
        /// Register address.
        address: u16,
        /// Written value.
        value: u8,
    },
    /// Read `$4015` with the supplied CPU open-bus value.
    ReadStatus {
        /// Pre-read CPU open-bus byte.
        open_bus: u8,
    },
}

/// Preloaded DMC memory image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DmcMemoryImage {
    /// CPU base address for byte zero.
    pub base_address: u16,
    /// Immutable sample bytes.
    pub bytes: Arc<[u8]>,
}

impl DmcMemoryImage {
    /// Construct an immutable image.
    pub fn new(base_address: u16, bytes: impl Into<Arc<[u8]>>) -> Self {
        Self {
            base_address,
            bytes: bytes.into(),
        }
    }
}

/// Immutable register-log timeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Timeline {
    region: Region,
    operations: Vec<ApuOperation>,
    dmc_memory: Option<DmcMemoryImage>,
    loop_range: Option<(u64, u64)>,
}

impl Timeline {
    /// Create a builder for a region.
    pub fn builder(region: Region) -> TimelineBuilder {
        TimelineBuilder {
            region,
            operations: Vec::new(),
            dmc_memory: None,
            loop_range: None,
        }
    }

    /// Selected hardware region.
    pub fn region(&self) -> Region {
        self.region
    }

    /// Sorted operation log. Same-cycle order is preserved.
    pub fn operations(&self) -> &[ApuOperation] {
        &self.operations
    }

    /// Optional preloaded DMC memory.
    pub fn dmc_memory(&self) -> Option<&DmcMemoryImage> {
        self.dmc_memory.as_ref()
    }

    /// Optional loop range `[start, end)` in CPU cycles.
    pub fn loop_range(&self) -> Option<(u64, u64)> {
        self.loop_range
    }

    /// Optional loop start cycle.
    pub fn loop_start_cycle(&self) -> Option<u64> {
        self.loop_range.map(|(start, _)| start)
    }

    /// Optional loop end cycle.
    pub fn loop_end_cycle(&self) -> Option<u64> {
        self.loop_range.map(|(_, end)| end)
    }

    /// Versioned content hash of the timeline and DMC image.
    pub fn content_hash(&self) -> [u8; 32] {
        let mut hasher = Sha256::new();
        hasher.update(b"chipcomposer-engine-timeline-v1\n");
        hasher.update(self.region.as_str().as_bytes());
        let (loop_start, loop_end) = self.loop_range.unwrap_or((0, 0));
        hasher.update(loop_start.to_le_bytes());
        hasher.update(loop_end.to_le_bytes());
        hasher.update([u8::from(self.loop_range.is_some())]);
        match &self.dmc_memory {
            Some(memory) => {
                hasher.update([1u8]);
                hasher.update(memory.base_address.to_le_bytes());
                hasher.update((memory.bytes.len() as u64).to_le_bytes());
                hasher.update(&memory.bytes);
            }
            None => hasher.update([0u8]),
        }
        hasher.update((self.operations.len() as u64).to_le_bytes());
        for operation in &self.operations {
            hasher.update(operation.cpu_cycle.to_le_bytes());
            match &operation.kind {
                ApuOperationKind::Write { address, value } => {
                    hasher.update([0u8]);
                    hasher.update(address.to_le_bytes());
                    hasher.update([*value]);
                }
                ApuOperationKind::ReadStatus { open_bus } => {
                    hasher.update([1u8]);
                    hasher.update([*open_bus]);
                }
            }
        }
        hasher.finalize().into()
    }
}

/// Timeline construction error.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum TimelineError {
    /// A loop length must be positive.
    #[error("timeline loop length must be greater than zero")]
    LoopEndZero,
    /// Retained for API compatibility; operations beyond a loop boundary are
    /// now preserved and ignored only while loop playback is enabled.
    #[error("operation at cycle {cycle} is outside loop length {loop_end_cycle}")]
    OperationOutsideLoop {
        /// Operation cycle.
        cycle: u64,
        /// Loop length.
        loop_end_cycle: u64,
    },
}

/// Builder for a [`Timeline`].
#[derive(Debug, Clone)]
pub struct TimelineBuilder {
    region: Region,
    operations: Vec<ApuOperation>,
    dmc_memory: Option<DmcMemoryImage>,
    loop_range: Option<(u64, u64)>,
}

impl TimelineBuilder {
    /// Append one register write.
    pub fn write(&mut self, cpu_cycle: u64, address: u16, value: u8) -> &mut Self {
        self.operations.push(ApuOperation {
            cpu_cycle,
            kind: ApuOperationKind::Write { address, value },
        });
        self
    }

    /// Append one `$4015` status read.
    pub fn read_status(&mut self, cpu_cycle: u64, open_bus: u8) -> &mut Self {
        self.operations.push(ApuOperation {
            cpu_cycle,
            kind: ApuOperationKind::ReadStatus { open_bus },
        });
        self
    }

    /// Attach preloaded DMC memory.
    pub fn dmc_memory(&mut self, base_address: u16, bytes: impl Into<Arc<[u8]>>) -> &mut Self {
        self.dmc_memory = Some(DmcMemoryImage::new(base_address, bytes));
        self
    }

    /// Set the repeating loop range in CPU cycles.
    pub fn loop_range(&mut self, start: u64, end: u64) -> &mut Self {
        self.loop_range = Some((start, end));
        self
    }

    /// Set a whole-timeline loop length in CPU cycles.
    pub fn loop_end_cycle(&mut self, cycle: u64) -> &mut Self {
        self.loop_range = Some((0, cycle));
        self
    }

    /// Discard operations at or after `cycle`.
    ///
    /// Explicit opt-in helper for callers that intentionally clip a timeline.
    /// The canonical compiler preserves later sections and relies on the engine
    /// context to restrict looping to [`Timeline::loop_range`].
    pub fn truncate_after(&mut self, cycle: u64) -> &mut Self {
        self.operations
            .retain(|operation| operation.cpu_cycle < cycle);
        self
    }

    /// Validate, sort, and freeze the timeline.
    ///
    /// Operations at or after a declared loop boundary are preserved. When
    /// looping is enabled the context repeats only `[loop_start, loop_end)`;
    /// when looping is disabled it continues through the full timeline.
    pub fn build(mut self) -> Result<Timeline, TimelineError> {
        if let Some((loop_start, loop_end)) = self.loop_range
            && (loop_end == 0 || loop_start >= loop_end)
        {
            return Err(TimelineError::LoopEndZero);
        }
        self.operations.sort_by_key(|operation| operation.cpu_cycle);
        Ok(Timeline {
            region: self.region,
            operations: self.operations,
            dmc_memory: self.dmc_memory,
            loop_range: self.loop_range,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Timeline, TimelineError};
    use nes_hardware::Region;

    #[test]
    fn builder_sorts_stably_and_hashes_deterministically() {
        let mut builder = Timeline::builder(Region::Ntsc);
        builder.write(10, 0x4015, 0x01);
        builder.write(0, 0x4000, 0xBF);
        builder.write(0, 0x4002, 8);
        let timeline = builder.build().unwrap();
        assert_eq!(timeline.operations()[0].cpu_cycle, 0);
        assert_eq!(timeline.operations()[2].cpu_cycle, 10);
        assert_eq!(timeline.content_hash(), timeline.clone().content_hash());
    }

    #[test]
    fn loop_operations_after_the_boundary_are_preserved() {
        let mut builder = Timeline::builder(Region::Ntsc);
        builder.loop_end_cycle(32);
        builder.write(16, 0x4015, 1);
        builder.write(32, 0x4015, 0);
        let timeline = builder.build().unwrap();
        assert_eq!(timeline.operations().len(), 2);
        assert_eq!(timeline.loop_range(), Some((0, 32)));
        let mut zero = Timeline::builder(Region::Ntsc);
        zero.loop_end_cycle(0);
        assert_eq!(zero.build(), Err(TimelineError::LoopEndZero));
        let mut inverted = Timeline::builder(Region::Ntsc);
        inverted.loop_range(10, 10);
        assert_eq!(inverted.build(), Err(TimelineError::LoopEndZero));
    }
}
