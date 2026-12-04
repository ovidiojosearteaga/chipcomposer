//! DMC, mixer, and canonical PCM integration tests.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use nes_apu::{Apu, DmaObserver, DmcMemory, RenderingMode, mix_channels};
use nes_hardware::Region;

fn write(apu: &mut impl ApuWrite, cycle: u64, address: u16, value: u8) {
    apu.write(cycle, address, value);
}

trait ApuWrite {
    fn write(&mut self, cycle: u64, address: u16, value: u8);
}

impl<M: DmcMemory, D: DmaObserver> ApuWrite for Apu<M, D> {
    fn write(&mut self, cycle: u64, address: u16, value: u8) {
        self.write_register(cycle, address, value)
            .unwrap_or_else(|error| panic!("write ${address:04X} at {cycle}: {error}"));
    }
}

struct Memory(Vec<u8>);

impl DmcMemory for Memory {
    fn read_dmc(&mut self, cpu_address: u16) -> u8 {
        let offset = usize::from(cpu_address.saturating_sub(0xC000));
        self.0.get(offset).copied().unwrap_or(0)
    }
}

struct CountingObserver(Arc<AtomicUsize>);

impl DmaObserver for CountingObserver {
    fn dmc_dma(&mut self, _start_cycle: u64, _stalled_cpu_cycles: u8) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }
}

#[test]
fn dmc_direct_load_and_length_status_are_visible() {
    let mut apu = Apu::new(Region::Ntsc);
    write(&mut apu, 0, 0x4011, 0x40);
    assert_eq!(apu.digital_state().dmc.output_level, 64);

    write(&mut apu, 0, 0x4010, 0x0F); // rate 15, no IRQ/loop
    write(&mut apu, 0, 0x4013, 0x00); // one byte
    write(&mut apu, 0, 0x4015, 0x10); // enable DMC
    let started = apu.digital_state().dmc;
    assert_eq!(started.sample_address, 0xC000);
    assert_eq!(started.sample_length_bytes, 1);
    assert_eq!(started.bytes_remaining, 1);
    assert_eq!(apu.read_register(0, 0x4015, 0).unwrap() & 0x10, 0x10);

    apu.advance_to(54).unwrap();
    let finished = apu.digital_state().dmc;
    assert_eq!(finished.bytes_remaining, 0);
    assert!(finished.output_level < 64, "null byte subtracts 2");
    assert_eq!(apu.read_register(54, 0x4015, 0).unwrap() & 0x10, 0);
}

#[test]
fn dmc_irq_status_is_reported_and_cleared_by_status_read() {
    let mut apu = Apu::new(Region::Ntsc);
    write(&mut apu, 0, 0x4010, 0x8F); // IRQ on, rate 15
    write(&mut apu, 0, 0x4013, 0x00);
    write(&mut apu, 0, 0x4015, 0x10);
    apu.advance_to(54).unwrap();
    assert!(apu.digital_state().dmc.irq_pending);

    let status = apu.read_register(54, 0x4015, 0).unwrap();
    assert_eq!(status & 0x80, 0x80);
    assert!(!apu.digital_state().dmc.irq_pending);
    assert_eq!(apu.read_register(54, 0x4015, 0).unwrap() & 0x80, 0);
}

#[test]
fn dmc_custom_memory_and_observer_are_used() {
    let observer_count = Arc::new(AtomicUsize::new(0));
    let mut apu = Apu::with_dmc_memory(
        Region::Ntsc,
        Memory(vec![0xFF; 16]),
        CountingObserver(observer_count.clone()),
    );
    write(&mut apu, 0, 0x4011, 0x00);
    write(&mut apu, 0, 0x4010, 0x0F);
    write(&mut apu, 0, 0x4013, 0x00);
    write(&mut apu, 0, 0x4015, 0x10);
    apu.advance_to(54).unwrap();
    assert_eq!(observer_count.load(Ordering::Relaxed), 1);
    assert!(apu.digital_state().dmc.output_level > 0);
}

#[test]
fn mixer_output_is_deterministic_and_silence_is_zero() {
    let mut silent = Apu::new(Region::Ntsc);
    let mut samples = vec![1; 128];
    silent.render_mono_frames(&mut samples);
    assert!(samples.iter().all(|sample| *sample == 0));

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
        Memory(Vec::new()),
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
