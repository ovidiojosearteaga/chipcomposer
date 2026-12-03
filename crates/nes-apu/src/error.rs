//! Typed errors for the APU trace skeleton.

/// An APU operation that cannot be represented by this milestone.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ApuError {
    /// The caller requested a cycle earlier than the last processed cycle.
    #[error("non-monotonic APU cycle: last {last_cycle}, requested {requested_cycle}")]
    NonMonotonicCycle {
        /// Last cycle already processed.
        last_cycle: u64,
        /// Requested earlier cycle.
        requested_cycle: u64,
    },

    /// A register is outside the pulse/triangle trace-skeleton scope.
    #[error("register ${address:04X} is not implemented by the pulse/triangle trace skeleton")]
    UnsupportedRegister {
        /// Unsupported CPU address.
        address: u16,
    },
}
