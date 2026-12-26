//! DMC output unit, memory reader, and APU-side fetch observer hooks.
//!
//! Sources: NESdev "APU DMC" output unit, address/length, rates, loop/IRQ, and
//! `docs/01-hardware-research.md` §7; DMA/DMC interaction scope in §8.
//!
//! Scope: this is an APU-only reader/output model. The memory reader is
//! synchronous with a declared fetch-availability policy: a fetch is serviced
//! at the modeled CPU cycle where the reader request condition (playback
//! enabled, empty sample buffer, and nonzero bytes remaining) becomes true, and
//! the returned byte enters the one-byte sample buffer. That policy is not a
//! hardware DMC DMA timing model: it does not adjust APU time, and does not
//! model CPU stalls, CPU bus arbitration, get/put phases, OAM DMA, or
//! driver/game instruction timing.
//!
//! The output unit is clocked by the region-specific DMC rate timer and runs
//! regardless of whether sample playback is enabled. It consumes fetched bytes
//! least-significant-bit first, eight output clocks per byte. When a byte cycle
//! finishes and the sample buffer is empty, the output level is held unchanged
//! for the next eight timer clocks and the empty-buffer check repeats.
//!
//! Timer grid and reload rule: NESdev "APU" (timer/divider overview) and
//! "APU DMC" document that pulse/noise/DMC timer inputs are clocked on every
//! second CPU cycle (the APU phase grid) and that rate-table periods are even
//! CPU-cycle intervals. NESdev "APU Divider" documents that changing a
//! divider's period reload value does not affect its current counter. This
//! model therefore advances the DMC timer only on APU timer ticks supplied by
//! [`Apu`](crate::Apu), keeps `timer_counter` in CPU-cycle units while counting
//! down by two CPU cycles per APU tick, and changes only the reload period on
//! `$4010` writes. The current countdown runs to its next output clock; that
//! clock's reload and subsequent spacing use the newly selected rate.
//!
//! Deterministic reset starts at an empty-shifter boundary with the empty-buffer
//! counter zero, so the first DMC timer clock checks the sample buffer. The
//! reset countdown and the APU phase reset (`apu_phase = 0`) are deterministic
//! emulation/product policy, not a claim of universal physical reset phase.

use nes_hardware::{Region, dmc_rate_cpu_cycles};

/// Nonblocking, allocation-free one-byte DMC memory reader.
///
/// The APU calls this only for a synchronous APU-side fetch with the decoded
/// sample address. It never performs file, device, or logging I/O.
pub trait DmcMemory {
    /// Read exactly one byte from a valid mapped CPU address.
    fn read_dmc(&mut self, cpu_address: u16) -> u8;
}

/// One APU-side DMC reader fetch observed by the memory reader.
///
/// This value reports only the modeled CPU cycle and address of the fetch. It
/// does not include the fetched byte. It is not a CPU/DMA timing record: it
/// does not report CPU stall counts, fixed 4-cycle stalls, CPU bus arbitration,
/// OAM DMA interaction, DMA get/put phase, or game-cycle timing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct DmcFetch {
    /// Modeled CPU cycle at which the APU memory reader serviced this fetch
    /// (a request/service cycle, not a hardware DMA get cycle).
    pub cpu_cycle: u64,
    /// CPU address supplied to [`DmcMemory::read_dmc`] for this fetch.
    pub address: u16,
}

impl DmcFetch {
    /// Construct one APU-side reader-fetch observation.
    pub const fn new(cpu_cycle: u64, address: u16) -> Self {
        Self { cpu_cycle, address }
    }
}

/// Allocation-free observer for APU-side DMC reader fetches.
///
/// The APU invokes [`dmc_fetch`](Self::dmc_fetch) synchronously once per reader
/// fetch with a [`DmcFetch`] value. The APU performs no allocation, logging, or
/// I/O around the call; implementations must be non-blocking, allocation-free,
/// and bounded for real-time use.
///
/// This hook is not a CPU bus or DMA timing model. It deliberately does not
/// describe fixed 4-cycle CPU stalls, CPU arbitration, OAM interaction, DMA
/// get/put phases, or game timing; see [`DmcFetch`].
pub trait DmcFetchObserver {
    /// Observe one DMC reader fetch.
    fn dmc_fetch(&mut self, fetch: DmcFetch);
}

/// Historical trait name retained as an alias for [`DmcFetchObserver`].
///
/// New code should use [`DmcFetchObserver`]. The historical name does not mean
/// that this observer reports CPU DMA stall timing.
pub use DmcFetchObserver as DmaObserver;

/// Empty DMC memory used by the default trace APU.
#[derive(Debug, Clone, Copy, Default)]
pub struct NullDmcMemory;

impl DmcMemory for NullDmcMemory {
    fn read_dmc(&mut self, _cpu_address: u16) -> u8 {
        0
    }
}

/// No-op DMC fetch observer used by the default trace APU.
#[derive(Debug, Clone, Copy, Default)]
pub struct NullDmaObserver;

impl DmcFetchObserver for NullDmaObserver {
    fn dmc_fetch(&mut self, _fetch: DmcFetch) {}
}

/// Public debug/test snapshot of the DMC unit.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct DmcState {
    /// DMC reader enable bit (`$4015` D); not the output-unit active state.
    pub enabled: bool,
    /// `$4010` IRQ enable.
    pub irq_enabled: bool,
    /// `$4010` loop enable.
    pub loop_enabled: bool,
    /// `$4010` rate index.
    pub rate_index: u8,
    /// CPU cycles between output-unit clocks.
    pub period_cpu_cycles: u16,
    /// CPU-cycle countdown until the next output-unit clock on the APU-rate
    /// timer grid.
    ///
    /// The value is in CPU-cycle units matching the rate table and decrements
    /// by two on each APU timer tick (every second CPU cycle), so it does not
    /// change on the intervening CPU cycle.
    pub timer_counter: u16,
    /// Current 7-bit output level.
    pub output_level: u8,
    /// `$4012` decoded sample start address.
    pub sample_address: u16,
    /// `$4013` decoded sample length in bytes.
    pub sample_length_bytes: u16,
    /// Current reader address.
    pub current_address: u16,
    /// Bytes remaining to fetch in the current sample.
    pub bytes_remaining: u16,
    /// Buffered byte waiting for the output unit.
    pub buffer_byte: Option<u8>,
    /// Bits remaining in the current output byte.
    pub bits_remaining: u8,
    /// Current output shift register.
    pub shift_register: u8,
    /// Timer clocks remaining in the current empty-buffer inactivity cycle.
    ///
    /// `0` when the output unit is active or at an empty-shifter boundary.
    pub silence_clocks_remaining: u8,
    /// Pending sample-end IRQ.
    pub irq_pending: bool,
    /// Whether the output unit has no active bits.
    pub silence: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct Dmc {
    enabled: bool,
    irq_enabled: bool,
    loop_enabled: bool,
    rate_index: u8,
    period: u16,
    timer_counter: u16,
    output_level: u8,
    sample_address: u16,
    sample_length: u16,
    current_address: u16,
    bytes_remaining: u16,
    buffer: Option<u8>,
    bits_remaining: u8,
    shift_register: u8,
    silence_clocks_remaining: u8,
    irq_pending: bool,
}

impl Dmc {
    pub(crate) fn new(region: Region) -> Self {
        let period = dmc_rate_cpu_cycles(region, 0).unwrap_or(428);
        Self {
            enabled: false,
            irq_enabled: false,
            loop_enabled: false,
            rate_index: 0,
            period,
            timer_counter: period,
            output_level: 0,
            sample_address: 0xC000,
            sample_length: 1,
            current_address: 0xC000,
            bytes_remaining: 0,
            buffer: None,
            bits_remaining: 0,
            shift_register: 0,
            silence_clocks_remaining: 0,
            irq_pending: false,
        }
    }

    pub(crate) fn write_control(&mut self, value: u8, region: Region) {
        self.irq_enabled = value & 0x80 != 0;
        if !self.irq_enabled {
            self.irq_pending = false;
        }
        self.loop_enabled = value & 0x40 != 0;
        self.rate_index = value & 0x0F;
        self.period = dmc_rate_cpu_cycles(region, self.rate_index).unwrap_or(428);
        // NESdev "APU Divider"/"APU DMC": changing the period reload value
        // does not alter the divider's current counter. Keep timer_counter so
        // the current countdown expires on its existing schedule; the reload
        // at that output clock and later spacing use the new period.
    }

    pub(crate) fn write_direct_load(&mut self, value: u8) {
        self.output_level = value & 0x7F;
    }

    pub(crate) fn write_address(&mut self, value: u8) {
        self.sample_address = 0xC000 + 64 * u16::from(value);
    }

    pub(crate) fn write_length(&mut self, value: u8) {
        self.sample_length = 16 * u16::from(value) + 1;
    }

    pub(crate) fn set_enabled<M: DmcMemory, D: DmcFetchObserver>(
        &mut self,
        enabled: bool,
        cycle: u64,
        memory: &mut M,
        observer: &mut D,
    ) {
        if enabled {
            self.enabled = true;
            if self.bytes_remaining == 0 {
                self.restart();
            }
            self.fetch_if_needed(cycle, memory, observer);
        } else {
            self.enabled = false;
            self.bytes_remaining = 0;
            // The output level, sample buffer, shift register, bit counter, and
            // output-unit timing are preserved so already-buffered bits finish.
        }
    }

    fn restart(&mut self) {
        self.current_address = self.sample_address;
        self.bytes_remaining = self.sample_length;
        // Only the reader address/count reload. Output-unit state and the
        // one-byte sample buffer are not cleared by a restart.
    }

    fn fetch_if_needed<M: DmcMemory, D: DmcFetchObserver>(
        &mut self,
        cycle: u64,
        memory: &mut M,
        observer: &mut D,
    ) {
        if !self.enabled || self.buffer.is_some() || self.bytes_remaining == 0 {
            return;
        }
        let address = self.current_address;
        let byte = memory.read_dmc(address);
        observer.dmc_fetch(DmcFetch::new(cycle, address));
        self.buffer = Some(byte);
        self.current_address = if address == 0xFFFF {
            0x8000
        } else {
            address + 1
        };
        self.bytes_remaining -= 1;
        if self.bytes_remaining == 0 {
            if self.loop_enabled {
                self.current_address = self.sample_address;
                self.bytes_remaining = self.sample_length;
            } else if self.irq_enabled {
                self.irq_pending = true;
            }
        }
    }

    pub(crate) fn irq_pending(&self) -> bool {
        self.irq_pending
    }

    pub(crate) fn clear_irq(&mut self) {
        self.irq_pending = false;
    }

    pub(crate) fn bytes_remaining(&self) -> u16 {
        self.bytes_remaining
    }

    /// Advance the DMC timer by whole APU-rate ticks (every second CPU cycle).
    ///
    /// `first_tick_cycle` is the CPU cycle of the first APU timer tick in this
    /// batch; subsequent ticks are two CPU cycles apart. Output clocks and
    /// fetch observer timestamps are stamped at the exact CPU cycle of the APU
    /// timer tick that produced them. `timer_counter` remains in CPU-cycle
    /// units, so each tick subtracts two from the grid-aligned countdown.
    pub(crate) fn advance_apu_ticks<M: DmcMemory, D: DmcFetchObserver>(
        &mut self,
        ticks: u64,
        first_tick_cycle: u64,
        memory: &mut M,
        observer: &mut D,
    ) {
        if ticks == 0 {
            return;
        }
        let period_cpu = u64::from(self.period.max(2));
        debug_assert_eq!(
            period_cpu % 2,
            0,
            "DMC rate table periods are even CPU cycles"
        );
        let period_ticks = (period_cpu / 2).max(1);
        let until_next_ticks = u64::from(self.timer_counter.max(2)).div_ceil(2);
        if ticks < until_next_ticks {
            let elapsed_cpu = ticks * 2;
            self.timer_counter = (u64::from(self.timer_counter).saturating_sub(elapsed_cpu)) as u16;
            return;
        }
        let remaining_ticks = ticks - until_next_ticks;
        let clock_count = 1 + remaining_ticks / period_ticks;
        let remainder_ticks = remaining_ticks % period_ticks;
        for index in 0..clock_count {
            let tick_index = until_next_ticks + index.saturating_mul(period_ticks);
            let clock_cycle =
                first_tick_cycle.saturating_add(tick_index.saturating_sub(1).saturating_mul(2));
            self.clock_output(clock_cycle, memory, observer);
        }
        self.timer_counter = if remainder_ticks == 0 {
            self.period
        } else {
            (period_cpu - remainder_ticks * 2) as u16
        };
    }

    fn clock_output<M: DmcMemory, D: DmcFetchObserver>(
        &mut self,
        cycle: u64,
        memory: &mut M,
        observer: &mut D,
    ) {
        // The output unit clocks regardless of the $4015 enable bit.
        if self.bits_remaining > 0 {
            let bit = self.shift_register & 1;
            self.shift_register >>= 1;
            self.bits_remaining -= 1;
            if bit == 0 {
                if self.output_level >= 2 {
                    self.output_level -= 2;
                }
            } else if self.output_level <= 125 {
                self.output_level += 2;
            }
            if self.bits_remaining == 0 {
                self.check_buffer_after_clock(cycle, memory, observer);
            }
            return;
        }

        if self.silence_clocks_remaining > 0 {
            // Empty-buffer inactivity: no output-level update for eight timer
            // clocks, then repeat the empty-buffer check.
            self.silence_clocks_remaining -= 1;
            if self.silence_clocks_remaining == 0 {
                self.check_buffer_after_clock(cycle, memory, observer);
            }
            return;
        }

        // Empty-shifter boundary at the start of a timer clock (including the
        // deterministic reset state). Loading does not consume a bit clock.
        self.check_buffer_after_clock(cycle, memory, observer);
    }

    fn check_buffer_after_clock<M: DmcMemory, D: DmcFetchObserver>(
        &mut self,
        cycle: u64,
        memory: &mut M,
        observer: &mut D,
    ) {
        if let Some(byte) = self.buffer.take() {
            self.shift_register = byte;
            self.bits_remaining = 8;
            self.silence_clocks_remaining = 0;
            self.fetch_if_needed(cycle, memory, observer);
        } else {
            self.bits_remaining = 0;
            self.silence_clocks_remaining = 8;
        }
    }

    pub(crate) fn output_level(&self) -> u8 {
        self.output_level
    }

    pub(crate) fn state(&self) -> DmcState {
        DmcState {
            enabled: self.enabled,
            irq_enabled: self.irq_enabled,
            loop_enabled: self.loop_enabled,
            rate_index: self.rate_index,
            period_cpu_cycles: self.period,
            timer_counter: self.timer_counter,
            output_level: self.output_level,
            sample_address: self.sample_address,
            sample_length_bytes: self.sample_length,
            current_address: self.current_address,
            bytes_remaining: self.bytes_remaining,
            buffer_byte: self.buffer,
            bits_remaining: self.bits_remaining,
            shift_register: self.shift_register,
            silence_clocks_remaining: self.silence_clocks_remaining,
            irq_pending: self.irq_pending,
            silence: self.bits_remaining == 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Dmc, DmcFetch, DmcFetchObserver, DmcMemory};
    use nes_hardware::{Region, dmc_rate_cpu_cycles};

    fn dmc_with_control(region: Region, value: u8) -> Dmc {
        let mut dmc = Dmc::new(region);
        dmc.write_control(value, region);
        // These tests exercise output/reader/control semantics rather than the
        // `$4010` mid-countdown rule; start with the selected rate's countdown.
        dmc.timer_counter = dmc.period;
        dmc
    }

    trait DmcTestAdvance {
        fn advance_cpu_cycles<M: DmcMemory, D: DmcFetchObserver>(
            &mut self,
            cycles: u64,
            memory: &mut M,
            observer: &mut D,
            start_cycle: u64,
        );
    }

    impl DmcTestAdvance for Dmc {
        fn advance_cpu_cycles<M: DmcMemory, D: DmcFetchObserver>(
            &mut self,
            cycles: u64,
            memory: &mut M,
            observer: &mut D,
            start_cycle: u64,
        ) {
            if cycles == 0 {
                return;
            }
            assert_eq!(start_cycle % 2, 0, "unit tests use even start cycles");
            assert_eq!(cycles % 2, 0, "unit tests use even CPU-cycle spans");
            let ticks = cycles / 2;
            let first_tick_cycle = start_cycle + 2;
            self.advance_apu_ticks(ticks, first_tick_cycle, memory, observer);
        }
    }

    struct Memory {
        base: u16,
        bytes: Vec<u8>,
    }

    impl Memory {
        fn new(base: u16, bytes: Vec<u8>) -> Self {
            Self { base, bytes }
        }
    }

    impl DmcMemory for Memory {
        fn read_dmc(&mut self, cpu_address: u16) -> u8 {
            let offset = usize::from(cpu_address.saturating_sub(self.base));
            self.bytes.get(offset).copied().unwrap_or(0)
        }
    }

    #[derive(Default)]
    struct RecordingObserver {
        fetches: Vec<DmcFetch>,
    }

    impl DmcFetchObserver for RecordingObserver {
        fn dmc_fetch(&mut self, fetch: DmcFetch) {
            self.fetches.push(fetch);
        }
    }

    #[test]
    fn address_and_length_encoding_match_documentation() {
        let mut dmc = Dmc::new(Region::Ntsc);
        dmc.write_address(0);
        assert_eq!(dmc.state().sample_address, 0xC000);
        dmc.write_address(0xFF);
        assert_eq!(dmc.state().sample_address, 0xFFC0);
        dmc.write_length(0);
        assert_eq!(dmc.state().sample_length_bytes, 1);
        dmc.write_length(1);
        assert_eq!(dmc.state().sample_length_bytes, 17);
        dmc.write_length(255);
        assert_eq!(dmc.state().sample_length_bytes, 4081);
    }

    #[test]
    fn direct_load_is_seven_bit_and_delta_is_conditional() {
        let mut dmc = Dmc::new(Region::Ntsc);
        dmc.write_direct_load(0xFF);
        assert_eq!(dmc.state().output_level, 127);
        dmc.write_direct_load(0x81);
        assert_eq!(dmc.state().output_level, 1);

        dmc = dmc_with_control(Region::Ntsc, 0x0F); // rate 15, no loop/irq
        dmc.write_direct_load(0x81);
        dmc.write_length(0); // one byte
        dmc.write_direct_load(1);
        let mut memory = Memory::new(0xC000, vec![0x00]);
        let mut observer = RecordingObserver::default();
        dmc.set_enabled(true, 0, &mut memory, &mut observer);
        dmc.advance_cpu_cycles(54 * 9, &mut memory, &mut observer, 0);
        assert_eq!(
            dmc.state().output_level,
            1,
            "delta 0 at level 1 leaves the level unchanged"
        );
        assert_eq!(
            observer.fetches.len(),
            1,
            "one byte was fetched for the one-byte sample"
        );
    }

    #[test]
    fn level_126_with_delta_one_is_unchanged() {
        let mut dmc = dmc_with_control(Region::Ntsc, 0x0F);
        dmc.write_length(0);
        dmc.write_direct_load(126);
        let mut memory = Memory::new(0xC000, vec![0xFF]);
        let mut observer = RecordingObserver::default();
        dmc.set_enabled(true, 0, &mut memory, &mut observer);
        dmc.advance_cpu_cycles(54 * 9, &mut memory, &mut observer, 0);
        assert_eq!(
            dmc.state().output_level,
            126,
            "delta 1 at level 126 leaves the level unchanged (not 127)"
        );

        let mut dmc125 = dmc_with_control(Region::Ntsc, 0x0F);
        dmc125.write_length(0);
        dmc125.write_direct_load(125);
        let mut memory = Memory::new(0xC000, vec![0xFF]);
        let mut observer = RecordingObserver::default();
        dmc125.set_enabled(true, 0, &mut memory, &mut observer);
        dmc125.advance_cpu_cycles(54 * 9, &mut memory, &mut observer, 0);
        assert_eq!(
            dmc125.state().output_level,
            127,
            "delta 1 at level 125 increments by two to 127"
        );
    }

    #[test]
    fn output_unit_consumes_all_eight_bits_lsb_first_from_distinct_bytes() {
        let period = dmc_rate_cpu_cycles(Region::Ntsc, 15).expect("rate 15");
        let mut dmc = dmc_with_control(Region::Ntsc, 0x0F);
        dmc.write_length(1); // 17 bytes
        dmc.write_direct_load(100);
        // Byte 0 = 0x80 (LSB-first: seven 0 bits then one 1 bit).
        // Byte 1 = 0x01 (LSB-first: one 1 bit then seven 0 bits).
        let mut bytes = vec![0x00u8; 17];
        bytes[0] = 0x80;
        bytes[1] = 0x01;
        let mut memory = Memory::new(0xC000, bytes);
        let mut observer = RecordingObserver::default();

        dmc.set_enabled(true, 0, &mut memory, &mut observer);
        assert_eq!(
            observer.fetches,
            vec![DmcFetch::new(0, 0xC000)],
            "enabling with an empty buffer requests the first byte"
        );
        let started = dmc.state();
        assert_eq!(started.bytes_remaining, 16);
        assert_eq!(started.buffer_byte, Some(0x80));
        assert_eq!(started.current_address, 0xC001);
        assert_eq!(started.output_level, 100);
        assert_eq!(started.bits_remaining, 0);

        // First output clock loads the buffer into the shifter; it does not
        // consume a bit and immediately requests the next byte.
        dmc.advance_cpu_cycles(u64::from(period), &mut memory, &mut observer, 0);
        let loaded = dmc.state();
        assert_eq!(loaded.bits_remaining, 8);
        assert_eq!(loaded.shift_register, 0x80);
        assert_eq!(loaded.buffer_byte, Some(0x01));
        assert_eq!(loaded.current_address, 0xC002);
        assert_eq!(loaded.bytes_remaining, 15);
        assert_eq!(loaded.output_level, 100);
        assert!(!loaded.silence);
        assert_eq!(
            observer.fetches,
            vec![
                DmcFetch::new(0, 0xC000),
                DmcFetch::new(u64::from(period), 0xC001),
            ]
        );

        // Eight output clocks consume byte 0 LSB-first: seven decrements then
        // one increment, ending at 88. The final clock also loads byte 1 and
        // requests byte 2.
        let byte0_levels = [98u8, 96, 94, 92, 90, 88, 86, 88];
        for (index, expected) in byte0_levels.iter().enumerate() {
            let cycle = u64::from(period) * u64::from(index as u32 + 2);
            dmc.advance_cpu_cycles(
                u64::from(period),
                &mut memory,
                &mut observer,
                cycle - u64::from(period),
            );
            let state = dmc.state();
            assert_eq!(
                state.output_level,
                *expected,
                "byte 0 bit clock {}",
                index + 1
            );
            if index < 7 {
                assert_eq!(state.bits_remaining, 7 - index as u8);
            } else {
                assert_eq!(
                    state.bits_remaining, 8,
                    "the eighth clock loads the next buffered byte"
                );
            }
        }
        let after_byte0 = dmc.state();
        assert_eq!(
            after_byte0.bits_remaining, 8,
            "after the eighth bit, the next buffered byte is loaded"
        );
        assert_eq!(after_byte0.shift_register, 0x01);
        assert_eq!(after_byte0.buffer_byte, Some(0x00));
        assert_eq!(after_byte0.current_address, 0xC003);
        assert_eq!(after_byte0.bytes_remaining, 14);
        assert_eq!(
            observer.fetches.len(),
            3,
            "third byte fetched only when byte 0 finished its eight clocks"
        );
        assert_eq!(observer.fetches[2].cpu_cycle, u64::from(period) * 9);
        assert_eq!(observer.fetches[2].address, 0xC002);

        // Eight output clocks consume byte 1 LSB-first: one increment then
        // seven decrements, ending at 76.
        let byte1_levels = [90u8, 88, 86, 84, 82, 80, 78, 76];
        for (index, expected) in byte1_levels.iter().enumerate() {
            let clock_index = index as u64 + 10;
            let start = u64::from(period) * (clock_index - 1);
            dmc.advance_cpu_cycles(u64::from(period), &mut memory, &mut observer, start);
            assert_eq!(
                dmc.state().output_level,
                *expected,
                "byte 1 bit clock {}",
                index + 1
            );
        }
        assert_eq!(dmc.state().output_level, 76);
        assert_eq!(observer.fetches.len(), 4);
    }

    #[test]
    fn non_looping_sample_sets_irq_on_final_fetch_and_control_clears() {
        let mut dmc = dmc_with_control(Region::Ntsc, 0x8F); // IRQ on, rate 15
        dmc.write_length(0); // one byte
        let mut memory = Memory::new(0xC000, vec![0xAA]);
        let mut observer = RecordingObserver::default();
        dmc.set_enabled(true, 0, &mut memory, &mut observer);
        let state = dmc.state();
        assert_eq!(
            state.bytes_remaining, 0,
            "the synchronous fetch consumed the one-byte sample"
        );
        assert!(state.irq_pending, "IRQ is set on the final fetch");
        assert_eq!(
            state.bits_remaining, 0,
            "IRQ is set before the fetched byte's bits have played"
        );

        dmc.write_control(0x0F, Region::Ntsc); // clear $4010.7
        assert!(!dmc.irq_pending());
    }

    #[test]
    fn fetching_irq_while_irq_enable_stays_set_is_preserved() {
        let mut dmc = dmc_with_control(Region::Ntsc, 0x8F);
        dmc.write_length(0);
        let mut memory = Memory::new(0xC000, vec![0xAA]);
        let mut observer = RecordingObserver::default();
        dmc.set_enabled(true, 0, &mut memory, &mut observer);
        assert!(dmc.irq_pending());
        dmc.write_control(0x8F, Region::Ntsc); // still enabled
        assert!(dmc.irq_pending());
        dmc.clear_irq();
        assert!(!dmc.irq_pending());
    }

    #[test]
    fn looping_sample_reloads_address_and_length_without_irq() {
        let mut dmc = dmc_with_control(Region::Ntsc, 0x4F); // loop, rate 15
        dmc.write_address(0);
        dmc.write_length(0);
        let mut memory = Memory::new(0xC000, vec![0x55]);
        let mut observer = RecordingObserver::default();
        dmc.set_enabled(true, 0, &mut memory, &mut observer);
        let state = dmc.state();
        assert_eq!(
            state.current_address, 0xC000,
            "loop reloads the address after the final fetch"
        );
        assert_eq!(state.bytes_remaining, 1);
        assert!(!state.irq_pending);
        assert_eq!(state.buffer_byte, Some(0x55));
    }

    #[test]
    fn empty_buffer_holds_output_level_for_eight_timer_clocks_and_repeats() {
        let period = u64::from(dmc_rate_cpu_cycles(Region::Ntsc, 15).expect("rate 15"));
        let mut dmc = dmc_with_control(Region::Ntsc, 0x0F);
        dmc.write_length(0); // one byte
        dmc.write_direct_load(64);
        let mut memory = Memory::new(0xC000, vec![0x00]);
        let mut observer = RecordingObserver::default();
        dmc.set_enabled(true, 0, &mut memory, &mut observer);

        // Clock 1 loads the byte; clocks 2..=9 emit its eight zero bits and
        // reach the end of the sample.
        dmc.advance_cpu_cycles(period * 9, &mut memory, &mut observer, 0);
        let ended = dmc.state();
        assert_eq!(ended.output_level, 48);
        assert_eq!(ended.bits_remaining, 0);
        assert_eq!(ended.silence_clocks_remaining, 8);
        assert!(ended.silence);
        assert_eq!(ended.buffer_byte, None);
        assert_eq!(ended.bytes_remaining, 0);
        assert_eq!(observer.fetches.len(), 1);

        let mut elapsed = period * 9;
        // The next eight timer clocks make no output-level updates. The
        // eighth clock repeats the empty-buffer check and reloads the counter.
        for expected_remaining in [7u8, 6, 5, 4, 3, 2, 1, 8] {
            let start = elapsed;
            elapsed += period;
            dmc.advance_cpu_cycles(period, &mut memory, &mut observer, start);
            let state = dmc.state();
            assert_eq!(state.output_level, 48);
            assert_eq!(state.bits_remaining, 0);
            assert_eq!(state.silence_clocks_remaining, expected_remaining);
            assert_eq!(observer.fetches.len(), 1);
        }
    }

    #[test]
    fn reader_wraps_from_ffff_to_8000_once_per_fetched_byte() {
        let period = u64::from(dmc_rate_cpu_cycles(Region::Ntsc, 15).expect("rate 15"));
        let mut dmc = dmc_with_control(Region::Ntsc, 0x0F);
        dmc.write_address(0xFF); // $FFC0
        dmc.write_length(4); // 65 bytes
        let mut bytes = [0u8; 65];
        for (index, byte) in bytes.iter_mut().enumerate() {
            *byte = index as u8;
        }
        let mut memory = Memory::new(0x8000, {
            let mut full = vec![0u8; 0x8000];
            let start = usize::from(0xFFC0u16 - 0x8000u16);
            full[start..start + 64].copy_from_slice(&bytes[..64]);
            full[0] = bytes[64];
            full
        });
        let mut observer = RecordingObserver::default();
        dmc.set_enabled(true, 0, &mut memory, &mut observer);

        // Fetch #64 occurs at the load boundary of byte 63: 8*(64-2)+1 clocks.
        let fetch64_cycle = period * (1 + 8 * 62);
        dmc.advance_cpu_cycles(fetch64_cycle, &mut memory, &mut observer, 0);
        assert_eq!(observer.fetches.len(), 64);
        assert_eq!(observer.fetches[63].address, 0xFFFF);
        assert_eq!(observer.fetches[63].cpu_cycle, fetch64_cycle);
        assert_eq!(dmc.state().current_address, 0x8000);
        assert_eq!(dmc.state().bytes_remaining, 1);

        // Fetch #65 uses the wrapped $8000 address when byte 64 is loaded.
        let fetch65_cycle = period * (1 + 8 * 63);
        let remaining = fetch65_cycle - fetch64_cycle;
        dmc.advance_cpu_cycles(remaining, &mut memory, &mut observer, fetch64_cycle);
        assert_eq!(observer.fetches.len(), 65);
        assert_eq!(observer.fetches[64].address, 0x8000);
        assert_eq!(observer.fetches[64].cpu_cycle, fetch65_cycle);
        assert_eq!(dmc.state().current_address, 0x8001);
        assert_eq!(dmc.state().bytes_remaining, 0);
    }

    #[test]
    fn disable_preserves_output_level_shift_register_and_buffer() {
        let period = u64::from(dmc_rate_cpu_cycles(Region::Ntsc, 15).expect("rate 15"));
        let mut dmc = dmc_with_control(Region::Ntsc, 0x0F);
        dmc.write_length(1); // 17 bytes
        dmc.write_direct_load(64);
        let mut bytes = vec![0xFFu8; 17];
        bytes[0] = 0x80;
        bytes[1] = 0x01;
        let mut memory = Memory::new(0xC000, bytes);
        let mut observer = RecordingObserver::default();
        dmc.set_enabled(true, 0, &mut memory, &mut observer);

        // Load byte 0 and request byte 1, then emit two bits (both zero).
        dmc.advance_cpu_cycles(period * 3, &mut memory, &mut observer, 0);
        let before = dmc.state();
        assert_eq!(before.shift_register, 0x20);
        assert_eq!(before.bits_remaining, 6);
        assert_eq!(before.buffer_byte, Some(0x01));
        assert_eq!(before.output_level, 60);

        dmc.set_enabled(false, period * 3, &mut memory, &mut observer);
        let disabled = dmc.state();
        assert!(!disabled.enabled);
        assert_eq!(disabled.bytes_remaining, 0);
        assert_eq!(disabled.output_level, before.output_level);
        assert_eq!(disabled.shift_register, before.shift_register);
        assert_eq!(disabled.bits_remaining, before.bits_remaining);
        assert_eq!(disabled.buffer_byte, before.buffer_byte);

        // Finish byte 0's remaining six bits (five more zeros then bit 7 = 1),
        // then load the preserved buffered byte 1 (LSB-first one set bit at
        // bit 0). No further fetches occur after disable.
        dmc.advance_cpu_cycles(period * 6, &mut memory, &mut observer, period * 3);
        assert_eq!(
            dmc.state().output_level,
            52,
            "byte 0 (0x80) ends with net -12 from level 64"
        );
        assert_eq!(dmc.state().shift_register, 0x01);
        assert_eq!(dmc.state().bits_remaining, 8);

        dmc.advance_cpu_cycles(period * 8, &mut memory, &mut observer, period * 9);
        let finished = dmc.state();
        assert_eq!(
            finished.output_level, 40,
            "byte 1 (0x01) ends with net -12 from level 52"
        );
        assert_eq!(finished.bits_remaining, 0);
        assert_eq!(finished.buffer_byte, None);
        assert_eq!(finished.silence_clocks_remaining, 8);
        assert_eq!(
            observer.fetches.len(),
            2,
            "disable must not fetch more than the already-buffered byte"
        );
    }

    #[test]
    fn disable_preserves_buffered_byte_when_shifter_is_idle() {
        let period = u64::from(dmc_rate_cpu_cycles(Region::Ntsc, 15).expect("rate 15"));
        let mut dmc = dmc_with_control(Region::Ntsc, 0x0F);
        dmc.write_length(1);
        dmc.write_direct_load(64);
        let mut bytes = vec![0x00u8; 17];
        bytes[0] = 0xFF;
        let mut memory = Memory::new(0xC000, bytes);
        let mut observer = RecordingObserver::default();
        dmc.set_enabled(true, 0, &mut memory, &mut observer);
        dmc.set_enabled(false, 0, &mut memory, &mut observer);
        assert_eq!(dmc.state().buffer_byte, Some(0xFF));
        assert_eq!(dmc.state().bits_remaining, 0);

        // The output clock loads the preserved byte, then plays all eight bits.
        dmc.advance_cpu_cycles(period, &mut memory, &mut observer, 0);
        assert_eq!(dmc.state().bits_remaining, 8);
        dmc.advance_cpu_cycles(period * 8, &mut memory, &mut observer, period);
        let finished = dmc.state();
        assert_eq!(finished.output_level, 80);
        assert_eq!(finished.bits_remaining, 0);
        assert_eq!(observer.fetches.len(), 1);
    }

    #[test]
    fn reenable_restarts_only_when_bytes_remaining_is_zero() {
        let period = u64::from(dmc_rate_cpu_cycles(Region::Ntsc, 15).expect("rate 15"));
        let mut dmc = dmc_with_control(Region::Ntsc, 0x0F);
        dmc.write_address(0);
        dmc.write_length(1); // 17 bytes
        let mut memory = Memory::new(0xC000, vec![0x00; 17]);
        let mut observer = RecordingObserver::default();
        dmc.set_enabled(true, 0, &mut memory, &mut observer);

        dmc.advance_cpu_cycles(period * 3, &mut memory, &mut observer, 0);
        let active = dmc.state();
        assert_eq!(active.bytes_remaining, 15);
        assert_eq!(active.current_address, 0xC002);
        dmc.set_enabled(true, period * 3, &mut memory, &mut observer);
        let still_active = dmc.state();
        assert_eq!(
            still_active.bytes_remaining, active.bytes_remaining,
            "enabling an active sample does not restart the reader"
        );
        assert_eq!(still_active.current_address, active.current_address);

        dmc.set_enabled(false, period * 3, &mut memory, &mut observer);
        assert_eq!(dmc.state().bytes_remaining, 0);
        // Let the output unit finish the already-loaded and buffered bytes so
        // the sample buffer is empty before testing restart-time fetch.
        dmc.advance_cpu_cycles(period * 14, &mut memory, &mut observer, period * 3);
        assert_eq!(dmc.state().bits_remaining, 0);
        assert_eq!(dmc.state().buffer_byte, None);
        dmc.write_address(1); // $C040
        dmc.set_enabled(true, period * 17, &mut memory, &mut observer);
        let restarted = dmc.state();
        assert_eq!(restarted.bytes_remaining, 16);
        assert_eq!(
            restarted.current_address, 0xC041,
            "restart reloads sample_address then fetches/advances to C041"
        );
        assert_eq!(observer.fetches.len(), 3);
        assert_eq!(observer.fetches[2].cpu_cycle, period * 17);
        assert_eq!(observer.fetches[2].address, 0xC040);
    }
}
