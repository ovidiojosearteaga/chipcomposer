//! DMC timer-grid and `$4010` reload-countdown boundary tests.
//!
//! Hardware source locators:
//! - NESdev "APU" (timer/divider overview): pulse, noise, and DMC timer inputs
//!   are clocked on every second CPU cycle (the APU phase grid), so their
//!   rate-table periods are even CPU-cycle intervals; a divider's period reload
//!   value does not affect its current counter.
//! - NESdev "APU DMC": rate table CPU-cycle periods and output-unit behavior.
//! - NESdev "APU Divider": cross-channel divider reload/counter semantics.
//!
//! Owner-selected policy: deterministic reset uses the existing `apu_phase = 0`
//! grid (first advanced APU tick at CPU cycle 2) and the existing deterministic
//! DMC reset countdown from the initial rate-index-0 period. These are
//! emulation/product reset choices, not a claim of universal physical
//! power-on/reset phase.

use std::cell::RefCell;
use std::rc::Rc;

use nes_apu::{Apu, DmcFetch, DmcFetchObserver, DmcMemory};
use nes_hardware::{Region, dmc_rate_cpu_cycles};

struct Memory {
    bytes: Vec<u8>,
}

impl Memory {
    fn zeros(length: usize) -> Self {
        Self {
            bytes: vec![0; length],
        }
    }
}

impl DmcMemory for Memory {
    fn read_dmc(&mut self, cpu_address: u16) -> u8 {
        let Some(offset) = cpu_address.checked_sub(0xC000) else {
            return 0;
        };
        self.bytes.get(usize::from(offset)).copied().unwrap_or(0)
    }
}

#[derive(Clone)]
struct RecordingObserver(Rc<RefCell<Vec<DmcFetch>>>);

impl RecordingObserver {
    fn new() -> (Self, Rc<RefCell<Vec<DmcFetch>>>) {
        let fetches = Rc::new(RefCell::new(Vec::new()));
        (Self(Rc::clone(&fetches)), fetches)
    }
}

impl DmcFetchObserver for RecordingObserver {
    fn dmc_fetch(&mut self, fetch: DmcFetch) {
        self.0.borrow_mut().push(fetch);
    }
}

fn period(region: Region, index: u8) -> u64 {
    u64::from(dmc_rate_cpu_cycles(region, index).expect("valid DMC rate index"))
}

fn write(apu: &mut impl ApuWrite, cycle: u64, address: u16, value: u8) {
    apu.write(cycle, address, value);
}

trait ApuWrite {
    fn write(&mut self, cycle: u64, address: u16, value: u8);
}

impl<M: DmcMemory, D: DmcFetchObserver> ApuWrite for Apu<M, D> {
    fn write(&mut self, cycle: u64, address: u16, value: u8) {
        self.write_register(cycle, address, value)
            .unwrap_or_else(|error| panic!("write ${address:04X} at {cycle}: {error}"));
    }
}

fn setup(
    region: Region,
    rate_index: u8,
    sample_length_write: u8,
    memory: Memory,
) -> (Apu<Memory, RecordingObserver>, Rc<RefCell<Vec<DmcFetch>>>) {
    let (observer, fetches) = RecordingObserver::new();
    let mut apu = Apu::with_dmc_memory(region, memory, observer);
    write(&mut apu, 0, 0x4011, 64);
    write(&mut apu, 0, 0x4010, rate_index);
    write(&mut apu, 0, 0x4012, 0);
    write(&mut apu, 0, 0x4013, sample_length_write);
    write(&mut apu, 0, 0x4015, 0x10);
    (apu, fetches)
}

#[test]
fn dmc_timer_advances_only_on_apu_grid_and_is_split_invariant() {
    for region in [Region::Ntsc, Region::Pal] {
        let reset_period = period(region, 0);
        let rate15_period = period(region, 15);

        // The deterministic reset timer countdown is expressed in CPU-cycle
        // units but only decrements on the APU timer grid (every second CPU
        // cycle). The `$4010` write at cycle 0 changes the reload period, not
        // the reset countdown.
        let mut probe = Apu::new(region);
        write(&mut probe, 0, 0x4010, 0x0F);
        assert_eq!(
            probe.digital_state().dmc.timer_counter,
            reset_period as u16,
            "{region:?}: $4010 write preserves the reset countdown"
        );
        probe.advance_to(1).unwrap();
        assert_eq!(
            probe.digital_state().dmc.timer_counter,
            reset_period as u16,
            "{region:?}: odd CPU cycle does not clock the DMC timer input"
        );
        probe.advance_to(2).unwrap();
        assert_eq!(
            probe.digital_state().dmc.timer_counter,
            (reset_period - 2) as u16,
            "{region:?}: first APU-grid tick at CPU cycle 2 subtracts two"
        );

        let end = reset_period + 9 * rate15_period + 5;
        let expected_fetches = vec![
            DmcFetch::new(0, 0xC000),
            DmcFetch::new(reset_period, 0xC001),
            DmcFetch::new(reset_period + 8 * rate15_period, 0xC002),
        ];
        let expected_level_edges: Vec<u64> = (1..=9)
            .map(|clock| reset_period + clock * rate15_period)
            .collect();
        assert!(expected_level_edges.iter().all(|cycle| cycle % 2 == 0));

        let mut batched = setup(region, 0x0F, 1, Memory::zeros(17));
        batched.0.advance_to(end).unwrap();
        // Five CPU cycles after the last edge include two APU-grid ticks
        // (at +2 and +4), so the countdown is the selected period minus four.
        assert_eq!(
            batched.0.digital_state().dmc.timer_counter,
            (rate15_period - 4) as u16
        );
        assert_eq!(
            batched.1.borrow().as_slice(),
            expected_fetches.as_slice(),
            "{region:?}: batched fetch cycles occur at the exact APU timer edges"
        );

        for split in [1u64, reset_period - 1, reset_period] {
            let mut split_run = setup(region, 0x0F, 1, Memory::zeros(17));
            split_run.0.advance_to(split).unwrap();
            split_run.0.advance_to(end).unwrap();
            assert_eq!(
                split_run.0.digital_state(),
                batched.0.digital_state(),
                "{region:?}: split at cycle {split} must match batched advance"
            );
            assert_eq!(
                split_run.1.borrow().as_slice(),
                batched.1.borrow().as_slice(),
                "{region:?}: split at cycle {split} must preserve fetch cycles"
            );
        }

        // One-CPU-cycle stepping exposes every output-level edge and proves
        // every DMC clock lands on the selected even APU grid with exact
        // CPU-cycle period spacing.
        let mut fine = setup(region, 0x0F, 1, Memory::zeros(17));
        let mut previous_level = fine.0.digital_state().dmc.output_level;
        let mut level_edges = Vec::new();
        for cycle in 1..=end {
            fine.0.advance_to(cycle).unwrap();
            let level = fine.0.digital_state().dmc.output_level;
            if level != previous_level {
                level_edges.push(cycle);
                previous_level = level;
            }
        }
        assert_eq!(
            level_edges, expected_level_edges,
            "{region:?}: output-level edges must be even and rate-15 spaced after the reset countdown"
        );
        assert_eq!(fine.0.digital_state(), batched.0.digital_state());
        assert_eq!(fine.1.borrow().as_slice(), expected_fetches.as_slice());
    }
}

#[test]
fn dmc_period_spacing_matches_even_cpu_rate_table_on_selected_grid() {
    for region in [Region::Ntsc, Region::Pal] {
        let reset_period = period(region, 0);
        for index in 0..=15u8 {
            let selected_period = period(region, index);
            assert_eq!(
                selected_period % 2,
                0,
                "{region:?} rate index {index} must be an even CPU-cycle period"
            );

            let (mut apu, _fetches) = setup(region, index, 1, Memory::zeros(17));
            let end = reset_period + 4 * selected_period + 3;
            let expected_edges: Vec<u64> = (0..=4)
                .map(|clock| reset_period + clock * selected_period)
                .collect();

            let mut edges = Vec::new();
            let mut previous = apu.digital_state().dmc;
            for cycle in 1..=end {
                apu.advance_to(cycle).unwrap();
                let state = apu.digital_state().dmc;
                let changed = state.bits_remaining != previous.bits_remaining
                    || state.shift_register != previous.shift_register
                    || state.output_level != previous.output_level
                    || state.silence_clocks_remaining != previous.silence_clocks_remaining
                    || state.buffer_byte != previous.buffer_byte;
                if changed {
                    edges.push(cycle);
                }
                previous = state;
            }

            assert_eq!(
                edges, expected_edges,
                "{region:?} rate index {index}: first clock uses reset countdown, then exact selected CPU-cycle period on the even APU grid"
            );
            assert!(
                edges.iter().all(|cycle| cycle % 2 == 0),
                "{region:?} rate index {index}: every DMC timer edge must be on the APU phase grid"
            );
        }
    }
}

#[test]
fn dmc_4010_mid_count_writes_at_odd_and_even_cycles_preserve_countdown_until_next_reload() {
    for region in [Region::Ntsc, Region::Pal] {
        let reset_period = period(region, 0);
        let old_period = period(region, 8);
        let new_period = period(region, 15);
        assert!(old_period.is_multiple_of(2) && new_period.is_multiple_of(2));
        assert!(
            new_period < old_period - 40,
            "test setup uses a smaller new rate while old remaining countdown exceeds it"
        );

        // Mid-count write cycles: one even (on an APU tick) and one odd (between
        // ticks). Both are after the first DMC output clock at reset_period.
        for write_cycle in [reset_period + 40, reset_period + 41] {
            let (mut apu, fetches) = setup(region, 0x08, 1, Memory::zeros(17));

            apu.advance_to(reset_period).unwrap();
            let after_first_clock = apu.digital_state().dmc;
            assert_eq!(after_first_clock.output_level, 64);
            assert_eq!(after_first_clock.bits_remaining, 8);
            assert_eq!(after_first_clock.timer_counter, old_period as u16);
            assert_eq!(
                fetches.borrow().as_slice(),
                &[
                    DmcFetch::new(0, 0xC000),
                    DmcFetch::new(reset_period, 0xC001)
                ]
            );

            apu.advance_to(write_cycle).unwrap();
            let before_write = apu.digital_state().dmc;
            let fetches_before_write = fetches.borrow().len();
            let expected_remaining = (old_period - 40) as u16;
            assert_eq!(
                before_write.timer_counter, expected_remaining,
                "{region:?}: countdown before mid-count write at {write_cycle}"
            );
            assert_eq!(before_write.output_level, 64);
            assert_eq!(before_write.bits_remaining, 8);

            // Applying `$4010` at an odd or even cycle must not emit an output
            // clock and must not replace the current countdown.
            apu.write_register(write_cycle, 0x4010, 0x0F).unwrap();
            let after_write = apu.digital_state().dmc;
            assert_eq!(
                after_write.period_cpu_cycles, new_period as u16,
                "{region:?}: rate reload value changed at cycle {write_cycle}"
            );
            assert_eq!(after_write.rate_index, 0x0F);
            assert_eq!(
                after_write.timer_counter, before_write.timer_counter,
                "{region:?}: $4010 write at {write_cycle} must preserve current countdown"
            );
            assert_eq!(after_write.output_level, before_write.output_level);
            assert_eq!(after_write.bits_remaining, before_write.bits_remaining);
            assert_eq!(after_write.shift_register, before_write.shift_register);
            assert_eq!(after_write.buffer_byte, before_write.buffer_byte);
            assert_eq!(after_write.current_address, before_write.current_address);
            assert_eq!(after_write.bytes_remaining, before_write.bytes_remaining);
            assert_eq!(
                after_write.silence_clocks_remaining,
                before_write.silence_clocks_remaining
            );
            assert_eq!(after_write.irq_pending, before_write.irq_pending);
            assert_eq!(
                fetches.borrow().len(),
                fetches_before_write,
                "{region:?}: $4010 write at {write_cycle} must not trigger a fetch edge"
            );

            // The current old-rate countdown still expires at reset+old_period.
            let old_edge = reset_period + old_period;
            apu.advance_to(old_edge - 1).unwrap();
            assert_eq!(
                apu.digital_state().dmc.output_level,
                64,
                "{region:?}: no early edge before old-rate expiration (write at {write_cycle})"
            );
            apu.advance_to(old_edge).unwrap();
            let at_old_edge = apu.digital_state().dmc;
            assert_eq!(
                at_old_edge.output_level, 62,
                "{region:?}: current countdown expires at old-rate edge {old_edge} (write at {write_cycle})"
            );
            assert_eq!(at_old_edge.bits_remaining, 7);
            assert_eq!(at_old_edge.timer_counter, new_period as u16);

            // The reload at that output clock uses the newly selected period.
            let new_edge = old_edge + new_period;
            apu.advance_to(new_edge - 1).unwrap();
            assert_eq!(
                apu.digital_state().dmc.output_level,
                62,
                "{region:?}: no edge before new-period edge {new_edge} (write at {write_cycle})"
            );
            apu.advance_to(new_edge).unwrap();
            let at_new_edge = apu.digital_state().dmc;
            assert_eq!(
                at_new_edge.output_level, 60,
                "{region:?}: next edge after current output uses new rate at {new_edge} (write at {write_cycle})"
            );
            assert_eq!(at_new_edge.bits_remaining, 6);
            assert_eq!(at_new_edge.timer_counter, new_period as u16);
        }
    }
}
