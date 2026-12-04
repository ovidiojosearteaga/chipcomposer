//! DMC output unit, memory reader, and DMA observer hooks.
//!
//! Sources: NESdev "APU DMC" output unit, address/length, rates, loop/IRQ, and
//! `docs/01-hardware-research.md` §7. The reader is intentionally synchronous in
//! this trace skeleton: one buffered byte is fetched when the output unit needs
//! it. DMA stall timing is reported through [`DmaObserver`] but is not used to
//! delay the virtual CPU except for the declared observer value.

use nes_hardware::{Region, dmc_rate_cpu_cycles};

/// Nonblocking, allocation-free one-byte DMC memory reader.
pub trait DmcMemory {
    /// Read exactly one byte from a valid mapped CPU address.
    fn read_dmc(&mut self, cpu_address: u16) -> u8;
}

/// DMC DMA timing notification hook.
pub trait DmaObserver {
    /// Report one DMC DMA fetch starting at `start_cycle` with the declared
    /// stalled CPU cycles.
    fn dmc_dma(&mut self, start_cycle: u64, stalled_cpu_cycles: u8);
}

/// Empty DMC memory used by the default trace APU.
#[derive(Debug, Clone, Copy, Default)]
pub struct NullDmcMemory;

impl DmcMemory for NullDmcMemory {
    fn read_dmc(&mut self, _cpu_address: u16) -> u8 {
        0
    }
}

/// No-op DMA observer used by the default trace APU.
#[derive(Debug, Clone, Copy, Default)]
pub struct NullDmaObserver;

impl DmaObserver for NullDmaObserver {
    fn dmc_dma(&mut self, _start_cycle: u64, _stalled_cpu_cycles: u8) {}
}

/// Public debug/test snapshot of the DMC unit.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct DmcState {
    /// `$4015` enable/active state.
    pub enabled: bool,
    /// `$4010` IRQ enable.
    pub irq_enabled: bool,
    /// `$4010` loop enable.
    pub loop_enabled: bool,
    /// `$4010` rate index.
    pub rate_index: u8,
    /// CPU cycles between output-unit clocks.
    pub period_cpu_cycles: u16,
    /// CPU cycles until the next output-unit clock.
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
    irq_pending: bool,
    silence: bool,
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
            irq_pending: false,
            silence: true,
        }
    }

    pub(crate) fn write_control(&mut self, value: u8, region: Region) {
        self.irq_enabled = value & 0x80 != 0;
        self.loop_enabled = value & 0x40 != 0;
        self.rate_index = value & 0x0F;
        self.period = dmc_rate_cpu_cycles(region, self.rate_index).unwrap_or(428);
        self.timer_counter = self.period;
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

    pub(crate) fn set_enabled(&mut self, enabled: bool) {
        if enabled {
            self.enabled = true;
            if self.bytes_remaining == 0 {
                self.restart();
            }
        } else {
            self.enabled = false;
            self.bytes_remaining = 0;
            self.buffer = None;
            self.bits_remaining = 0;
            self.silence = true;
        }
    }

    fn restart(&mut self) {
        self.current_address = self.sample_address;
        self.bytes_remaining = self.sample_length;
        self.buffer = None;
        self.bits_remaining = 0;
        self.silence = false;
        self.timer_counter = self.period;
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

    pub(crate) fn advance_cpu_cycles<M: DmcMemory, D: DmaObserver>(
        &mut self,
        cycles: u64,
        memory: &mut M,
        observer: &mut D,
        start_cycle: u64,
    ) {
        if cycles == 0 {
            return;
        }
        let period = u64::from(self.period.max(1));
        let until_next = u64::from(self.timer_counter.max(1));
        if cycles < until_next {
            self.timer_counter = (until_next - cycles) as u16;
            return;
        }
        let mut remaining = cycles - until_next;
        self.clock_output(memory, observer, start_cycle);
        let steps = remaining / period;
        remaining %= period;
        for _ in 0..steps {
            self.clock_output(memory, observer, start_cycle);
        }
        self.timer_counter = if remaining == 0 {
            period as u16
        } else {
            (period - remaining) as u16
        };
    }

    fn clock_output<M: DmcMemory, D: DmaObserver>(
        &mut self,
        memory: &mut M,
        observer: &mut D,
        start_cycle: u64,
    ) {
        if !self.enabled {
            return;
        }
        if self.buffer.is_none() {
            if self.bytes_remaining == 0 {
                self.silence = true;
                return;
            }
            let byte = memory.read_dmc(self.current_address);
            observer.dmc_dma(start_cycle, 4);
            self.buffer = Some(byte);
            self.current_address = if self.current_address == 0xFFFF {
                0x8000
            } else {
                self.current_address + 1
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

        if let Some(byte) = self.buffer.take() {
            self.shift_register = byte;
            self.bits_remaining = 8;
            self.silence = false;
        }
        if self.bits_remaining == 0 {
            self.silence = true;
            return;
        }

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
            self.silence = self.buffer.is_none();
        }
        if self.bytes_remaining == 0 && self.buffer.is_none() && self.bits_remaining == 0 {
            self.enabled = false;
            self.silence = true;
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
            irq_pending: self.irq_pending,
            silence: self.silence,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{DmaObserver, Dmc, DmcMemory};
    use nes_hardware::Region;

    #[derive(Default)]
    struct Memory(Vec<u8>);
    impl DmcMemory for Memory {
        fn read_dmc(&mut self, _cpu_address: u16) -> u8 {
            self.0.first().copied().unwrap_or(0)
        }
    }

    #[derive(Default)]
    struct Observer {
        calls: u32,
    }
    impl DmaObserver for Observer {
        fn dmc_dma(&mut self, _start_cycle: u64, _stalled_cpu_cycles: u8) {
            self.calls += 1;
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

        dmc.write_control(0x0F, Region::Ntsc); // rate 15, no loop/irq
        dmc.write_length(0); // one byte
        dmc.write_direct_load(1);
        dmc.set_enabled(true);
        let mut memory = Memory(vec![0x00]);
        let mut observer = Observer::default();
        dmc.advance_cpu_cycles(54 * 8, &mut memory, &mut observer, 0);
        assert_eq!(
            dmc.state().output_level,
            1,
            "delta 0 at level 1 leaves the level unchanged"
        );
        assert_eq!(observer.calls, 1);
    }

    #[test]
    fn non_looping_sample_sets_irq_after_final_fetch_and_status_clears() {
        let mut dmc = Dmc::new(Region::Ntsc);
        dmc.write_control(0x8F, Region::Ntsc); // IRQ on, rate 15
        dmc.write_length(0); // one byte
        dmc.set_enabled(true);
        let mut memory = Memory(vec![0xAA]);
        let mut observer = Observer::default();
        dmc.advance_cpu_cycles(54, &mut memory, &mut observer, 0);
        assert_eq!(dmc.bytes_remaining(), 0);
        assert!(dmc.irq_pending());
        dmc.clear_irq();
        assert!(!dmc.irq_pending());
    }

    #[test]
    fn looping_sample_reloads_address_and_length() {
        let mut dmc = Dmc::new(Region::Ntsc);
        dmc.write_control(0x4F, Region::Ntsc); // loop, rate 15
        dmc.write_address(0);
        dmc.write_length(0);
        dmc.set_enabled(true);
        let mut memory = Memory(vec![0x55]);
        let mut observer = Observer::default();
        dmc.advance_cpu_cycles(54, &mut memory, &mut observer, 0);
        let state = dmc.state();
        assert_eq!(state.current_address, 0xC000);
        assert_eq!(state.bytes_remaining, 1);
        assert!(!state.irq_pending);
    }

    #[test]
    fn reader_wraps_from_ffff_to_8000() {
        let mut dmc = Dmc::new(Region::Ntsc);
        dmc.write_control(0x0F, Region::Ntsc);
        dmc.write_address(0xFF); // $FFC0
        dmc.write_length(4); // 65 bytes
        dmc.set_enabled(true);
        let mut memory = Memory(vec![0xAA; 65]);
        let mut observer = Observer::default();
        // 65 fetched bytes require 65 output bytes = 65 * 8 clocks.
        dmc.advance_cpu_cycles(54 * 65 * 8, &mut memory, &mut observer, 0);
        assert_eq!(dmc.state().current_address, 0x8001);
        assert_eq!(dmc.state().bytes_remaining, 0);
    }
}
