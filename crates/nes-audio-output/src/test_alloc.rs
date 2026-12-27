//! Test-only allocation/deallocation assertions for the RT callback guard.
//!
//! `allocation_counter::measure` reports total allocations and the net current
//! count. `count_current = allocations - deallocations`, so a pure
//! deallocation of memory allocated before the measured region yields
//! `count_total == 0` and negative `count_current`. Deriving deallocations as
//! `count_total - count_current` catches both fresh allocations and pure
//! deallocations (including dropping heap-owned objects in the callback).

use allocation_counter::AllocationInfo;

/// Allocation/deallocation counts recovered from one [`AllocationInfo`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct AllocDealloc {
    pub(crate) allocations: u64,
    pub(crate) deallocations: u64,
    pub(crate) alloc_bytes: u64,
    pub(crate) dealloc_bytes: u64,
}

pub(crate) fn summarize(info: AllocationInfo) -> AllocDealloc {
    let deallocations = i128::from(info.count_total) - i128::from(info.count_current);
    let dealloc_bytes = i128::from(info.bytes_total) - i128::from(info.bytes_current);
    AllocDealloc {
        allocations: info.count_total,
        deallocations: u64::try_from(deallocations.max(0)).unwrap_or(u64::MAX),
        alloc_bytes: info.bytes_total,
        dealloc_bytes: u64::try_from(dealloc_bytes.max(0)).unwrap_or(u64::MAX),
    }
}

/// Initialize allocation-counter TLS on this thread before timed guards.
pub(crate) fn warm() {
    let _ = allocation_counter::measure(|| {});
}

pub(crate) fn assert_no_alloc_or_dealloc(context: &str, info: AllocationInfo) {
    let delta = summarize(info);
    assert_eq!(
        delta.allocations, 0,
        "{context}: heap allocations in callback path: {info:?}"
    );
    assert_eq!(
        delta.deallocations, 0,
        "{context}: heap deallocations in callback path: {info:?}"
    );
    assert_eq!(
        delta.alloc_bytes, 0,
        "{context}: allocated bytes in callback path: {info:?}"
    );
    assert_eq!(
        delta.dealloc_bytes, 0,
        "{context}: deallocated bytes in callback path: {info:?}"
    );
    assert_eq!(info.count_total, 0, "{context}: count_total: {info:?}");
    assert_eq!(
        info.count_current, 0,
        "{context}: count_current (negative means pure deallocation): {info:?}"
    );
    assert_eq!(info.bytes_total, 0, "{context}: bytes_total: {info:?}");
    assert_eq!(
        info.bytes_current, 0,
        "{context}: bytes_current (negative means pure deallocation): {info:?}"
    );
}

/// Warm TLS, measure one closure, and assert zero allocations and zero
/// deallocations. The closure itself must not perform control/test-side work
/// that allocates.
pub(crate) fn measure_clean<F: FnOnce()>(context: &str, f: F) -> AllocationInfo {
    warm();
    let info = allocation_counter::measure(f);
    assert_no_alloc_or_dealloc(context, info);
    info
}
