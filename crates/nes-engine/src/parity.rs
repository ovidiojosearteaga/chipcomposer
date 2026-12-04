//! Direct-engine vs target-driver trace comparison scaffolding.
//!
//! No target driver is approved yet. This module defines the comparison
//! contract so direct and exported traces can be checked without implying
//! parity when the target trace is absent.

use crate::timeline::Timeline;

/// Parity status for one direct/target trace pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ParityStatus {
    /// Target trace is absent; no parity claim is possible.
    MissingTarget,
    /// Operation logs match exactly.
    Match,
    /// Operation logs differ.
    Diverged,
}

/// Comparison result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceParity {
    /// Direct timeline hash.
    pub direct_hash: [u8; 32],
    /// Target timeline hash, when present.
    pub target_hash: Option<[u8; 32]>,
    /// Parity status.
    pub status: ParityStatus,
    /// First differing operation index, when the traces diverge.
    pub first_difference: Option<usize>,
}

/// Compare a direct engine timeline against an optional target-driver timeline.
pub fn compare_traces(direct: &Timeline, target: Option<&Timeline>) -> TraceParity {
    let direct_hash = direct.content_hash();
    let Some(target) = target else {
        return TraceParity {
            direct_hash,
            target_hash: None,
            status: ParityStatus::MissingTarget,
            first_difference: None,
        };
    };
    let target_hash = target.content_hash();
    let direct_ops = direct.operations();
    let target_ops = target.operations();
    let first_difference = direct_ops
        .iter()
        .zip(target_ops)
        .position(|(left, right)| left != right)
        .or_else(|| {
            if direct_ops.len() == target_ops.len() {
                None
            } else {
                Some(direct_ops.len().min(target_ops.len()))
            }
        });
    TraceParity {
        direct_hash,
        target_hash: Some(target_hash),
        status: if first_difference.is_none() && direct_hash == target_hash {
            ParityStatus::Match
        } else {
            ParityStatus::Diverged
        },
        first_difference,
    }
}

#[cfg(test)]
mod tests {
    use super::{ParityStatus, compare_traces};
    use crate::timeline::Timeline;
    use nes_hardware::Region;

    fn timeline(value: u8) -> Timeline {
        let mut builder = Timeline::builder(Region::Ntsc);
        builder.write(0, 0x4015, value);
        builder.build().unwrap()
    }

    #[test]
    fn missing_target_never_claims_parity() {
        let result = compare_traces(&timeline(1), None);
        assert_eq!(result.status, ParityStatus::MissingTarget);
        assert!(result.target_hash.is_none());
    }

    #[test]
    fn matching_and_diverging_targets_are_explicit() {
        let direct = timeline(1);
        assert_eq!(
            compare_traces(&direct, Some(&direct)).status,
            ParityStatus::Match
        );

        let target = timeline(2);
        let result = compare_traces(&direct, Some(&target));
        assert_eq!(result.status, ParityStatus::Diverged);
        assert_eq!(result.first_difference, Some(0));
    }
}
