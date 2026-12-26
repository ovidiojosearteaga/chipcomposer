//! DMC, mixer, and canonical PCM integration tests.

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use nes_apu::{Apu, DmcFetch, DmcFetchObserver, DmcMemory, RenderingMode, mix_channels};
use nes_hardware::{Region, TRIANGLE_SEQUENCE, dmc_rate_cpu_cycles};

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

struct Memory {
    base: u16,
    bytes: Vec<u8>,
}

impl Memory {
    fn new(bytes: Vec<u8>) -> Self {
        Self {
            base: 0xC000,
            bytes,
        }
    }

    fn with_base(base: u16, bytes: Vec<u8>) -> Self {
        Self { base, bytes }
    }
}

impl DmcMemory for Memory {
    fn read_dmc(&mut self, cpu_address: u16) -> u8 {
        let offset = usize::from(cpu_address.saturating_sub(self.base));
        self.bytes.get(offset).copied().unwrap_or(0)
    }
}

struct CountingObserver(Arc<AtomicUsize>);

impl DmcFetchObserver for CountingObserver {
    fn dmc_fetch(&mut self, _fetch: DmcFetch) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }
}

#[derive(Clone)]
struct RecordingObserver(Arc<Mutex<Vec<DmcFetch>>>);

impl RecordingObserver {
    fn new() -> (Self, Arc<Mutex<Vec<DmcFetch>>>) {
        let fetches = Arc::new(Mutex::new(Vec::new()));
        (Self(fetches.clone()), fetches)
    }
}

impl DmcFetchObserver for RecordingObserver {
    fn dmc_fetch(&mut self, fetch: DmcFetch) {
        self.0.lock().expect("observer lock").push(fetch);
    }
}

fn recorded(handle: &Arc<Mutex<Vec<DmcFetch>>>) -> Vec<DmcFetch> {
    handle.lock().expect("observer lock").clone()
}

/// First DMC timer output clock for a deterministic-reset APU whose `$4010`
/// write at cycle 0 selects another rate.
///
/// The reset countdown starts at the region's rate-index-0 period, and a
/// `$4010` write changes the reload period without rewriting that current
/// countdown. The first output clock therefore occurs at the reset countdown
/// (an APU-grid cycle); its reload and later clocks use the selected period.
fn reset_dmc_clock_cycle(region: Region) -> u64 {
    u64::from(dmc_rate_cpu_cycles(region, 0).expect("rate 0"))
}

#[test]
fn dmc_direct_load_and_length_status_are_visible() {
    let mut apu = Apu::new(Region::Ntsc);
    write(&mut apu, 0, 0x4011, 0x40);
    assert_eq!(apu.digital_state().dmc.output_level, 64);

    write(&mut apu, 0, 0x4010, 0x0F); // rate 15, no IRQ/loop
    write(&mut apu, 0, 0x4013, 0x01); // 17 bytes
    write(&mut apu, 0, 0x4015, 0x10); // enable DMC
    let started = apu.digital_state().dmc;
    assert_eq!(started.sample_address, 0xC000);
    assert_eq!(started.sample_length_bytes, 17);
    assert_eq!(
        started.bytes_remaining, 16,
        "enabling with an empty buffer synchronously fetches the first byte"
    );
    assert_eq!(started.buffer_byte, Some(0), "null memory returns zero");
    assert_eq!(apu.read_register(0, 0x4015, 0).unwrap() & 0x10, 0x10);

    let first_clock = reset_dmc_clock_cycle(Region::Ntsc);
    let period = u64::from(dmc_rate_cpu_cycles(Region::Ntsc, 15).expect("rate 15"));

    // The first output clock only loads the buffered byte into the shifter.
    apu.advance_to(first_clock).unwrap();
    let loaded = apu.digital_state().dmc;
    assert_eq!(loaded.output_level, 64);
    assert_eq!(loaded.bits_remaining, 8);
    assert_eq!(loaded.shift_register, 0);
    assert_eq!(loaded.bytes_remaining, 15);

    // The first bit update occurs on the second output clock.
    apu.advance_to(first_clock + period).unwrap();
    let bit_one = apu.digital_state().dmc;
    assert_eq!(bit_one.output_level, 62, "null byte subtracts 2");
    assert_eq!(bit_one.bits_remaining, 7);
    assert_eq!(
        apu.read_register(first_clock + period, 0x4015, 0).unwrap() & 0x10,
        0x10
    );
}

#[test]
fn dmc_irq_is_reported_without_read_clear_and_clears_by_writes() {
    let mut apu = Apu::new(Region::Ntsc);
    write(&mut apu, 0, 0x4010, 0x8F); // IRQ on, rate 15
    write(&mut apu, 0, 0x4013, 0x00); // one byte
    write(&mut apu, 0, 0x4015, 0x10);
    assert!(
        apu.digital_state().dmc.irq_pending,
        "IRQ is set when the final non-loop byte is fetched"
    );
    assert_eq!(
        apu.digital_state().dmc.bits_remaining,
        0,
        "IRQ is asserted before any bit of the fetched byte has played"
    );

    let first_read = apu.read_register(0, 0x4015, 0).unwrap();
    assert_eq!(first_read & 0x80, 0x80);
    assert!(
        apu.digital_state().dmc.irq_pending,
        "$4015 read reports but does not clear DMC IRQ"
    );
    let later_read = apu.read_register(54, 0x4015, 0).unwrap();
    assert_eq!(later_read & 0x80, 0x80);
    assert!(apu.digital_state().dmc.irq_pending);

    // Any $4015 write clears the DMC IRQ.
    write(&mut apu, 54, 0x4015, 0x00);
    assert!(!apu.digital_state().dmc.irq_pending);
    assert_eq!(apu.read_register(54, 0x4015, 0).unwrap() & 0x80, 0);

    // Verify clearing $4010.7 clears a pending IRQ; keeping it set preserves.
    let mut control = Apu::new(Region::Ntsc);
    write(&mut control, 0, 0x4010, 0x8F);
    write(&mut control, 0, 0x4013, 0x00);
    write(&mut control, 0, 0x4015, 0x10);
    assert!(control.digital_state().dmc.irq_pending);
    write(&mut control, 0, 0x4010, 0x8F);
    assert!(control.digital_state().dmc.irq_pending);
    write(&mut control, 0, 0x4010, 0x0F);
    assert!(!control.digital_state().dmc.irq_pending);

    // A $4015 write that does not set DMC D also clears the IRQ.
    let mut other_write = Apu::new(Region::Ntsc);
    write(&mut other_write, 0, 0x4010, 0x8F);
    write(&mut other_write, 0, 0x4013, 0x00);
    write(&mut other_write, 0, 0x4015, 0x10);
    assert!(other_write.digital_state().dmc.irq_pending);
    write(&mut other_write, 0, 0x4015, 0x01);
    assert!(!other_write.digital_state().dmc.irq_pending);
    assert_eq!(other_write.read_register(0, 0x4015, 0).unwrap() & 0x80, 0);

    // A $4015 write with D set clears the old IRQ; restarting a longer sample
    // does not immediately reassert it before the final fetch.
    let mut set_write = Apu::new(Region::Ntsc);
    write(&mut set_write, 0, 0x4010, 0x8F);
    write(&mut set_write, 0, 0x4013, 0x00); // one byte
    write(&mut set_write, 0, 0x4015, 0x10);
    assert!(set_write.digital_state().dmc.irq_pending);
    let first_clock = reset_dmc_clock_cycle(Region::Ntsc);
    set_write.advance_to(first_clock).unwrap(); // load the old buffered byte
    assert!(set_write.digital_state().dmc.irq_pending);
    write(&mut set_write, first_clock, 0x4013, 0x01); // 17-byte reload for next start
    write(&mut set_write, first_clock, 0x4015, 0x10);
    let restarted = set_write.digital_state().dmc;
    assert!(!restarted.irq_pending);
    assert_eq!(restarted.bytes_remaining, 16);
}

#[test]
fn dmc_irq_is_not_set_when_looping_or_irq_disabled() {
    let mut looped = Apu::new(Region::Ntsc);
    write(&mut looped, 0, 0x4010, 0xCF); // loop on, IRQ on, rate 15
    write(&mut looped, 0, 0x4013, 0x00);
    write(&mut looped, 0, 0x4015, 0x10);
    assert!(!looped.digital_state().dmc.irq_pending);
    assert_eq!(looped.digital_state().dmc.bytes_remaining, 1);
    assert_eq!(looped.digital_state().dmc.current_address, 0xC000);

    let mut no_irq = Apu::new(Region::Ntsc);
    write(&mut no_irq, 0, 0x4010, 0x0F);
    write(&mut no_irq, 0, 0x4013, 0x00);
    write(&mut no_irq, 0, 0x4015, 0x10);
    assert!(!no_irq.digital_state().dmc.irq_pending);
    assert_eq!(no_irq.digital_state().dmc.bytes_remaining, 0);
}

#[test]
fn dmc_disable_preserves_active_shifter_and_buffered_byte() {
    let (observer, fetches) = RecordingObserver::new();
    let mut bytes = vec![0x00u8; 17];
    bytes[0] = 0x80;
    bytes[1] = 0x01;
    let mut apu = Apu::with_dmc_memory(Region::Ntsc, Memory::new(bytes), observer);
    write(&mut apu, 0, 0x4010, 0x0F);
    write(&mut apu, 0, 0x4011, 64);
    write(&mut apu, 0, 0x4013, 0x01); // 17 bytes
    write(&mut apu, 0, 0x4015, 0x10);
    assert_eq!(recorded(&fetches).len(), 1);

    let first_clock = reset_dmc_clock_cycle(Region::Ntsc);
    let period = u64::from(dmc_rate_cpu_cycles(Region::Ntsc, 15).expect("rate 15"));
    let three_clocks = first_clock + 2 * period;

    // Clock 1 loads byte 0 and requests byte 1; clocks 2-3 emit two zero bits.
    apu.advance_to(three_clocks).unwrap();
    let before = apu.digital_state().dmc;
    assert_eq!(before.shift_register, 0x20);
    assert_eq!(before.bits_remaining, 6);
    assert_eq!(before.buffer_byte, Some(0x01));
    assert_eq!(before.bytes_remaining, 15);
    assert_eq!(before.output_level, 60);
    assert_eq!(recorded(&fetches).len(), 2);

    write(&mut apu, three_clocks, 0x4015, 0x00); // disable DMC
    let disabled = apu.digital_state().dmc;
    assert!(!disabled.enabled);
    assert_eq!(disabled.bytes_remaining, 0);
    assert_eq!(disabled.shift_register, before.shift_register);
    assert_eq!(disabled.bits_remaining, before.bits_remaining);
    assert_eq!(disabled.buffer_byte, before.buffer_byte);
    assert_eq!(disabled.output_level, before.output_level);
    assert_eq!(
        apu.read_register(three_clocks, 0x4015, 0).unwrap() & 0x10,
        0,
        "status D reports bytes remaining, not active shifter bits"
    );

    // Finish the remaining six bits of byte 0 (0x80 ends net -12), then load
    // the preserved buffered byte 1 (0x01) without any new fetch.
    apu.advance_to(first_clock + 8 * period).unwrap();
    assert_eq!(apu.digital_state().dmc.output_level, 52);
    assert_eq!(apu.digital_state().dmc.shift_register, 0x01);
    assert_eq!(apu.digital_state().dmc.bits_remaining, 8);
    assert_eq!(apu.digital_state().dmc.buffer_byte, None);
    assert_eq!(recorded(&fetches).len(), 2);

    apu.advance_to(first_clock + 16 * period).unwrap();
    let finished = apu.digital_state().dmc;
    assert_eq!(finished.output_level, 40);
    assert_eq!(finished.bits_remaining, 0);
    assert_eq!(finished.buffer_byte, None);
    assert_eq!(recorded(&fetches).len(), 2);

    apu.advance_to(first_clock + 24 * period).unwrap();
    assert_eq!(apu.digital_state().dmc.output_level, 40);
    assert_eq!(recorded(&fetches).len(), 2);
}

#[test]
fn dmc_disable_preserves_buffered_byte_when_shifter_is_idle() {
    let (observer, fetches) = RecordingObserver::new();
    let mut bytes = vec![0x00u8; 17];
    bytes[0] = 0xFF;
    let mut apu = Apu::with_dmc_memory(Region::Ntsc, Memory::new(bytes), observer);
    write(&mut apu, 0, 0x4010, 0x0F);
    write(&mut apu, 0, 0x4011, 64);
    write(&mut apu, 0, 0x4013, 0x01);
    write(&mut apu, 0, 0x4015, 0x10);
    write(&mut apu, 0, 0x4015, 0x00); // disable before the first timer clock
    let disabled = apu.digital_state().dmc;
    assert_eq!(disabled.buffer_byte, Some(0xFF));
    assert_eq!(disabled.bits_remaining, 0);
    assert_eq!(recorded(&fetches).len(), 1);

    let first_clock = reset_dmc_clock_cycle(Region::Ntsc);
    let period = u64::from(dmc_rate_cpu_cycles(Region::Ntsc, 15).expect("rate 15"));
    apu.advance_to(first_clock + 8 * period).unwrap();
    let played = apu.digital_state().dmc;
    assert_eq!(played.output_level, 80);
    assert_eq!(played.bits_remaining, 0);
    assert_eq!(recorded(&fetches).len(), 1);
}

#[test]
fn dmc_reenable_restarts_only_when_bytes_remaining_is_zero() {
    let (observer, _fetches) = RecordingObserver::new();
    let mut apu = Apu::with_dmc_memory(Region::Ntsc, Memory::new(vec![0x00; 17]), observer);
    write(&mut apu, 0, 0x4010, 0x0F);
    write(&mut apu, 0, 0x4013, 0x01); // 17 bytes
    write(&mut apu, 0, 0x4015, 0x10);
    let first_clock = reset_dmc_clock_cycle(Region::Ntsc);
    apu.advance_to(first_clock).unwrap();
    let active = apu.digital_state().dmc;
    assert_eq!(active.bytes_remaining, 15);
    assert_eq!(active.current_address, 0xC002);

    write(&mut apu, first_clock, 0x4015, 0x10);
    let still_active = apu.digital_state().dmc;
    assert_eq!(still_active.bytes_remaining, active.bytes_remaining);
    assert_eq!(still_active.current_address, active.current_address);

    write(&mut apu, first_clock, 0x4012, 0x01); // reload address $C040
    write(&mut apu, first_clock, 0x4015, 0x00);
    assert_eq!(apu.digital_state().dmc.bytes_remaining, 0);
    write(&mut apu, first_clock, 0x4015, 0x10);
    let restarted = apu.digital_state().dmc;
    assert_eq!(restarted.bytes_remaining, 17);
    assert_eq!(
        restarted.current_address, 0xC040,
        "restart reloads the reader address before the next fetch"
    );
}

#[test]
fn dmc_custom_memory_and_fetch_observer_report_cycle_and_address() {
    let (observer, fetches) = RecordingObserver::new();
    let mut bytes = vec![0x00u8; 17];
    bytes[0] = 0x80;
    bytes[1] = 0x01;
    bytes[2] = 0xAA;
    let mut apu = Apu::with_dmc_memory(Region::Ntsc, Memory::new(bytes), observer);
    write(&mut apu, 0, 0x4010, 0x0F);
    write(&mut apu, 0, 0x4011, 100);
    write(&mut apu, 0, 0x4013, 0x01);
    write(&mut apu, 0, 0x4015, 0x10);
    assert_eq!(recorded(&fetches), vec![DmcFetch::new(0, 0xC000)]);

    let first_clock = reset_dmc_clock_cycle(Region::Ntsc);
    let period = u64::from(dmc_rate_cpu_cycles(Region::Ntsc, 15).expect("rate 15"));

    // Clock 1 loads byte 0 into the shifter and requests byte 1.
    apu.advance_to(first_clock).unwrap();
    assert_eq!(
        recorded(&fetches),
        vec![DmcFetch::new(0, 0xC000), DmcFetch::new(first_clock, 0xC001),]
    );
    assert_eq!(apu.digital_state().dmc.output_level, 100);

    // Output clocks 2..=8 consume bits but perform no fetch.
    for clock in 2..=8u64 {
        apu.advance_to(first_clock + (clock - 1) * period).unwrap();
        assert_eq!(
            recorded(&fetches).len(),
            2,
            "observer reports fetches, not output bit clocks"
        );
    }
    // Clock 9 finishes byte 0, loads byte 1, and requests byte 2.
    let ninth_clock = first_clock + 8 * period;
    apu.advance_to(ninth_clock).unwrap();
    assert_eq!(
        recorded(&fetches),
        vec![
            DmcFetch::new(0, 0xC000),
            DmcFetch::new(first_clock, 0xC001),
            DmcFetch::new(ninth_clock, 0xC002),
        ]
    );
}

#[test]
fn batched_and_fine_grained_advances_report_identical_fetch_events() {
    fn setup(observer: RecordingObserver) -> Apu<Memory, RecordingObserver> {
        let mut bytes = vec![0x00u8; 17];
        for (index, byte) in bytes.iter_mut().enumerate() {
            *byte = (index as u8).wrapping_mul(17);
        }
        let mut apu = Apu::with_dmc_memory(Region::Ntsc, Memory::new(bytes), observer);
        write(&mut apu, 0, 0x4010, 0x0F);
        write(&mut apu, 0, 0x4013, 0x01);
        write(&mut apu, 0, 0x4015, 0x10);
        apu
    }

    let (observer_a, fetches_a) = RecordingObserver::new();
    let mut batched = setup(observer_a);
    batched.advance_to(18 * 54).unwrap();

    let (observer_b, fetches_b) = RecordingObserver::new();
    let mut fine = setup(observer_b);
    for cycle in 1..=18u64 {
        fine.advance_to(cycle * 54).unwrap();
    }

    assert_eq!(recorded(&fetches_a), recorded(&fetches_b));
    assert_eq!(batched.digital_state(), fine.digital_state());
}

#[test]
fn dmc_region_rates_and_byte_timing_cover_ntsc_and_pal() {
    for region in [Region::Ntsc, Region::Pal] {
        let mut apu = Apu::new(region);
        for index in 0..=15u8 {
            write(&mut apu, 0, 0x4010, index);
            assert_eq!(
                apu.digital_state().dmc.period_cpu_cycles,
                dmc_rate_cpu_cycles(region, index).unwrap(),
                "{region:?} rate index {index}"
            );
        }

        let period = u64::from(dmc_rate_cpu_cycles(region, 15).unwrap());
        let first_clock = reset_dmc_clock_cycle(region);
        let mut apu =
            Apu::with_dmc_memory(region, Memory::new(vec![0x00]), RecordingObserver::new().0);
        write(&mut apu, 0, 0x4010, 0x0F);
        write(&mut apu, 0, 0x4011, 64);
        write(&mut apu, 0, 0x4013, 0x00); // one byte
        write(&mut apu, 0, 0x4015, 0x10);

        apu.advance_to(first_clock).unwrap();
        let loaded = apu.digital_state().dmc;
        assert_eq!(loaded.bits_remaining, 8);
        assert_eq!(loaded.output_level, 64);
        apu.advance_to(first_clock + period).unwrap();
        assert_eq!(apu.digital_state().dmc.output_level, 62);
        apu.advance_to(first_clock + 8 * period).unwrap();
        let ended = apu.digital_state().dmc;
        assert_eq!(ended.output_level, 48);
        assert_eq!(ended.bits_remaining, 0);
        assert_eq!(ended.silence_clocks_remaining, 8);
        apu.advance_to(first_clock + 16 * period).unwrap();
        assert_eq!(apu.digital_state().dmc.output_level, 48);
    }
}

#[test]
fn dmc_wrap_from_ffff_to_8000_uses_region_period_in_both_regions() {
    for region in [Region::Ntsc, Region::Pal] {
        let period = u64::from(dmc_rate_cpu_cycles(region, 15).unwrap());
        let first_clock = reset_dmc_clock_cycle(region);
        let (observer, fetches) = RecordingObserver::new();
        let mut memory_bytes = vec![0u8; 0x8000];
        for (index, byte) in memory_bytes.iter_mut().enumerate() {
            *byte = index as u8;
        }
        let mut apu =
            Apu::with_dmc_memory(region, Memory::with_base(0x8000, memory_bytes), observer);
        write(&mut apu, 0, 0x4010, 0x0F);
        write(&mut apu, 0, 0x4012, 0xFF); // $FFC0
        write(&mut apu, 0, 0x4013, 0x04); // 65 bytes
        write(&mut apu, 0, 0x4015, 0x10);

        let fetch64_cycle = first_clock + 8 * 62 * period;
        apu.advance_to(fetch64_cycle).unwrap();
        let fetches_now = recorded(&fetches);
        assert_eq!(fetches_now.len(), 64);
        assert_eq!(fetches_now[63].address, 0xFFFF);
        assert_eq!(fetches_now[63].cpu_cycle, fetch64_cycle);
        assert_eq!(apu.digital_state().dmc.current_address, 0x8000);
        assert_eq!(apu.digital_state().dmc.bytes_remaining, 1);

        let fetch65_cycle = first_clock + 8 * 63 * period;
        apu.advance_to(fetch65_cycle).unwrap();
        let fetches_now = recorded(&fetches);
        assert_eq!(fetches_now.len(), 65);
        assert_eq!(fetches_now[64].address, 0x8000);
        assert_eq!(fetches_now[64].cpu_cycle, fetch65_cycle);
        assert_eq!(apu.digital_state().dmc.current_address, 0x8001);
        assert_eq!(apu.digital_state().dmc.bytes_remaining, 0);
    }
}

#[test]
fn dmc_level_126_ignores_delta_one_and_feeds_mixer() {
    let mut apu = Apu::with_dmc_memory(
        Region::Ntsc,
        Memory::new(vec![0xFF]),
        RecordingObserver::new().0,
    );
    write(&mut apu, 0, 0x4010, 0x0F);
    write(&mut apu, 0, 0x4011, 126);
    write(&mut apu, 0, 0x4013, 0x00);
    write(&mut apu, 0, 0x4015, 0x10);
    let first_clock = reset_dmc_clock_cycle(Region::Ntsc);
    let period = u64::from(dmc_rate_cpu_cycles(Region::Ntsc, 15).expect("rate 15"));
    apu.advance_to(first_clock + 8 * period).unwrap();
    let state = apu.digital_state();
    assert_eq!(state.dmc.output_level, 126);
    assert_eq!(
        state.triangle.output, TRIANGLE_SEQUENCE[0],
        "deterministic reset holds triangle DAC 15"
    );
    assert_eq!(
        apu.current_sample(),
        mix_channels(0, 0, state.triangle.output, 0, 126)
    );
}

#[test]
fn mixer_output_is_deterministic_with_held_reset_dac_baseline() {
    let mut reset = Apu::new(Region::Ntsc);
    let mut samples = vec![1; 128];
    reset.render_mono_frames(&mut samples);
    let baseline = mix_channels(0, 0, TRIANGLE_SEQUENCE[0], 0, 0);
    assert!(
        samples.iter().all(|sample| *sample == baseline),
        "deterministic reset holds the triangle DAC baseline steadily"
    );

    assert_eq!(mix_channels(0, 0, 0, 0, 0), 0);
    assert!(mix_channels(15, 15, 15, 15, 127) > 30_000);
}

#[test]
fn pcm_rendering_is_block_partition_invariant() {
    fn setup() -> Apu {
        let mut apu = Apu::new(Region::Ntsc);
        write(&mut apu, 0, 0x4015, 0x0B); // pulse 1, pulse 2, noise
        write(&mut apu, 0, 0x4000, 0xBF);
        write(&mut apu, 0, 0x4002, 8);
        write(&mut apu, 0, 0x4003, 0x00);
        write(&mut apu, 0, 0x4004, 0xBF);
        write(&mut apu, 0, 0x4006, 8);
        write(&mut apu, 0, 0x4007, 0x00);
        write(&mut apu, 0, 0x400C, 0x3F);
        write(&mut apu, 0, 0x400E, 0x05);
        write(&mut apu, 0, 0x400F, 0x00);
        apu
    }

    let frames = 777;
    let mut one = setup();
    let mut expected = vec![0i16; frames];
    one.render_mono_frames(&mut expected);

    let mut partitioned = setup();
    let mut actual = vec![0i16; frames];
    let mut offset = 0;
    for chunk in [1usize, 17, 256, 3, 500] {
        let end = (offset + chunk).min(frames);
        partitioned.render_mono_frames(&mut actual[offset..end]);
        offset = end;
        if offset == frames {
            break;
        }
    }
    assert_eq!(actual, expected);
}

#[test]
fn pulse_and_dmc_contribute_to_canonical_pcm() {
    let mut apu = Apu::new(Region::Ntsc);
    write(&mut apu, 0, 0x4015, 0x01);
    write(&mut apu, 0, 0x4000, 0xBF);
    write(&mut apu, 0, 0x4002, 8);
    write(&mut apu, 0, 0x4003, 0x00);
    let mut samples = vec![0i16; 256];
    apu.render_mono_frames(&mut samples);
    assert!(samples.iter().any(|sample| *sample > 0));

    let mut dmc = Apu::new(Region::Ntsc);
    write(&mut dmc, 0, 0x4011, 0x7F);
    let mut dmc_samples = vec![0i16; 16];
    dmc.render_mono_frames(&mut dmc_samples);
    assert!(dmc_samples.iter().all(|sample| *sample > 0));
}

#[test]
fn band_limited_mode_is_distinct_and_block_partition_invariant() {
    fn setup(mode: RenderingMode) -> Apu {
        let mut apu = Apu::new(Region::Ntsc);
        write(&mut apu, 0, 0x4015, 0x0B);
        write(&mut apu, 0, 0x4000, 0xBF);
        write(&mut apu, 0, 0x4002, 8);
        write(&mut apu, 0, 0x4003, 0x00);
        write(&mut apu, 0, 0x400C, 0x3F);
        write(&mut apu, 0, 0x400E, 0x00);
        write(&mut apu, 0, 0x400F, 0x00);
        apu.set_rendering_mode(mode);
        apu
    }

    let mut trace = setup(RenderingMode::Trace);
    let mut limited = setup(RenderingMode::BandLimitedBox4);
    let mut trace_pcm = vec![0i16; 512];
    let mut limited_pcm = vec![0i16; 512];
    trace.render_mono_frames(&mut trace_pcm);
    limited.render_mono_frames(&mut limited_pcm);
    assert_ne!(trace_pcm, limited_pcm);

    let mut partitioned = setup(RenderingMode::BandLimitedBox4);
    let mut actual = vec![0i16; 512];
    let mut offset = 0;
    for block in [1usize, 17, 256, 3, 500] {
        let end = (offset + block).min(512);
        partitioned.render_mono_frames(&mut actual[offset..end]);
        offset = end;
        if offset == 512 {
            break;
        }
    }
    assert_eq!(actual, limited_pcm);
}

#[test]
fn rational_sample_phase_covers_expected_cpu_cycles() {
    let mut apu = Apu::with_dmc_memory_and_sample_rate(
        Region::Ntsc,
        Memory::new(Vec::new()),
        CountingObserver(Arc::new(AtomicUsize::new(0))),
        44_100,
    );
    let mut samples = vec![0i16; 44_100];
    apu.render_mono_frames(&mut samples);
    // One second of 44.1 kHz frames is one CPU second plus/minus one frame of
    // integer phase truncation.
    let expected = 1_789_772u64;
    assert!(
        apu.last_cycle().abs_diff(expected) <= 64,
        "last cycle {}",
        apu.last_cycle()
    );
}
