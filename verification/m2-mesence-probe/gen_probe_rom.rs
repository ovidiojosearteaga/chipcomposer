//! Deterministic project-owned NROM generated 6502 probe generator.
//!
//! Build with plain `rustc` (no external assembler or crates):
//!
//! ```text
//! rustc -O verification/m2-mesence-probe/gen_probe_rom.rs -o /tmp/m2_mesence_gen
//! /tmp/m2_mesence_gen verification/m2-mesence-probe/m2_mesence_probe_v1.nes
//! ```
//!
//! The emitted image is a 16 KiB PRG / 8 KiB CHR NROM (mapper 0, vertical
//! mirroring) with a deterministic reset routine that emits ordered APU
//! register writes/reads through normal 6502 LDA/STA cadence and writes marker
//! bytes `0..=9` to fixed RAM address `$00F0` for capture checkpoints.
//!
//! This file deliberately contains no third-party code and no MesenCE source
//! or binary. The generated ROM is project-owned and checked in byte-for-byte.

use std::convert::TryFrom;
use std::env;
use std::fs;
use std::process::ExitCode;

const CODE_BASE: u16 = 0xC000;
const PRG_SIZE: usize = 16 * 1024;
const CHR_SIZE: usize = 8 * 1024;
const SAMPLE_ADDRESS: u16 = 0xE000; // $4012=$80 -> $C000 + 64*$80
const SAMPLE_BYTE: u8 = 0xFF; // all 1 bits: 8 DMC delta +2 updates from a low load
const IRQ_HANDLER_OFFSET: usize = 0x1000;
const MARKER_ADDRESS: u8 = 0xF0;
const READ_SCRATCH_ADDRESS: u8 = 0xF1;

struct ProbeAsm {
    code: Vec<u8>,
}

impl ProbeAsm {
    fn new() -> Self {
        Self { code: Vec::new() }
    }

    fn current_address(&self) -> u16 {
        CODE_BASE + u16::try_from(self.code.len()).expect("probe code fits in PRG")
    }

    fn emit(&mut self, bytes: &[u8]) {
        self.code.extend_from_slice(bytes);
    }

    /// `LDA #imm` (2 bytes, 2 CPU cycles).
    fn lda_imm(&mut self, value: u8) {
        self.emit(&[0xA9, value]);
    }

    /// `STA abs` (3 bytes, 4 CPU cycles; the write bus cycle is the final cycle).
    fn sta_abs(&mut self, address: u16) {
        let [lo, hi] = address.to_le_bytes();
        self.emit(&[0x8D, lo, hi]);
    }

    /// `STA zp` (2 bytes, 3 CPU cycles; the write bus cycle is the final cycle).
    fn sta_zp(&mut self, address: u8) {
        self.emit(&[0x85, address]);
    }

    /// `LDA abs` (3 bytes, 4 CPU cycles).
    fn lda_abs(&mut self, address: u16) {
        let [lo, hi] = address.to_le_bytes();
        self.emit(&[0xAD, lo, hi]);
    }

    /// `NOP` (1 byte, 2 CPU cycles).
    fn nop(&mut self) {
        self.emit(&[0xEA]);
    }

    /// `JMP abs` (3 bytes, 3 CPU cycles).
    fn jmp_abs(&mut self, address: u16) {
        let [lo, hi] = address.to_le_bytes();
        self.emit(&[0x4C, lo, hi]);
    }

    /// Emit `count` NOPs (2 CPU cycles each) as a deterministic delay.
    fn delay_nops(&mut self, count: usize) {
        for _ in 0..count {
            self.nop();
        }
    }

    /// Emit an APU register write at normal CPU-emitted LDA/STA spacing.
    fn apu_write(&mut self, address: u16, value: u8) {
        self.lda_imm(value);
        self.sta_abs(address);
    }

    /// Emit a CPU `$4015` status read and store it in scratch RAM `$00F1`.
    /// The read callback captures the actual CPU read cycle, address, and value.
    fn apu_read_4015(&mut self) {
        self.lda_abs(0x4015);
        self.sta_zp(READ_SCRATCH_ADDRESS);
    }

    /// Emit a CPU test-mode `$4018..=$401A` read and store it in scratch RAM.
    fn apu_test_mode_read(&mut self, address: u16) {
        self.lda_abs(address);
        self.sta_zp(READ_SCRATCH_ADDRESS);
    }

    /// Write a checkpoint marker to fixed RAM address `$00F0`.
    fn marker(&mut self, value: u8) {
        self.lda_imm(value);
        self.sta_zp(MARKER_ADDRESS);
    }
}

fn build_rom() -> Result<Vec<u8>, String> {
    let mut asm = ProbeAsm::new();

    // Enable Pulse 1, Pulse 2, Triangle, and Noise before loading timers.
    asm.apu_write(0x4015, 0x0F);

    // Pulse 1: duty 2 (50%), constant volume 12, halt/length hold.
    asm.apu_write(0x4000, 0xBC);
    // Pulse 1 sweep: disabled with negate bit set (register setup only).
    asm.apu_write(0x4001, 0x08);
    // Pulse 1 timer low = $20 (real period 32; 66 CPU-cycle sequencer step).
    asm.apu_write(0x4002, 0x20);
    // Pulse 1 timer high = length index 1, period high bits 0, restart phase/envelope.
    asm.apu_write(0x4003, 0x08);

    // Pulse 2: duty 3 (inverted 25%/75% hardware pattern), constant volume 10, halt.
    asm.apu_write(0x4004, 0xFA);
    // Pulse 2 sweep: disabled.
    asm.apu_write(0x4005, 0x00);
    // Pulse 2 timer low = $40 (real period 64; 130 CPU-cycle sequencer step).
    asm.apu_write(0x4006, 0x40);
    // Pulse 2 timer high = length index 1, period high bits 0.
    asm.apu_write(0x4007, 0x08);

    // Triangle: linear control/halt on, linear reload $7F, period $20, length index 1.
    asm.apu_write(0x4008, 0xFF);
    asm.apu_write(0x400A, 0x20);
    asm.apu_write(0x400B, 0x08);

    // Noise: halt/constant volume 9, normal mode period index 4, length index 1.
    asm.apu_write(0x400C, 0x39);
    asm.apu_write(0x400E, 0x04);
    asm.apu_write(0x400F, 0x08);

    // Move the M=1 write away from a triangle timer expiry so both the declared
    // ChipComposer $4017 delay policy and MesenCE's delay activate the triangle
    // sequencer between the same two timer expiries.
    asm.delay_nops(10);
    // $4017=$C0: five-step mode, IRQ inhibit, immediate quarter+half clock (M=1)
    // which reloads the triangle linear counter while its reload flag is set.
    asm.apu_write(0x4017, 0xC0);
    asm.delay_nops(50);
    asm.marker(0); // pulse/triangle/noise active, five-step inhibit frame state

    asm.delay_nops(140);
    asm.marker(1); // later pulse duty, triangle steps, and noise LFSR progression

    // $4017=$40: four-step mode with IRQ inhibit.
    asm.apu_write(0x4017, 0x40);
    asm.delay_nops(15);
    asm.marker(2); // settled four-step inhibit frame state

    // $4017=$80: five-step mode without IRQ inhibit (M=1 immediate clock).
    asm.apu_write(0x4017, 0x80);
    asm.delay_nops(15);
    asm.marker(3); // settled five-step inhibit frame state

    // DMC setup: all DMC playback/direct-load registers, IRQ on, loop off,
    // rate index 15 (54 CPU cycles per output bit), sample at $E000, length 1.
    asm.apu_write(0x4010, 0x4F); // loop enable setup value, then final control below
    asm.apu_write(0x4010, 0x8F); // IRQ enable, loop off, rate index 15
    asm.apu_write(0x4012, 0x80); // sample address $E000
    asm.apu_write(0x4013, 0x00); // 1 byte (16*0 + 1)
    asm.apu_write(0x4011, 0x40); // direct load 64 before playback is enabled
    asm.marker(4); // DMC direct-load 64, reader disabled

    asm.apu_write(0x4011, 0x20); // direct load 32
    asm.marker(5); // DMC direct-load 32, reader disabled

    // Enable all five channels including DMC. CPU-emitted DMC DMA may stall the
    // CPU for a few cycles; the trace records the actual resulting CPU cycles.
    asm.apu_write(0x4015, 0x1F);
    asm.delay_nops(50);
    asm.marker(6); // DMC byte fetched/IRQ status set; before output-unit bit clocks

    // Wait far past the reset DMC timer boundary (cycle 428) and the complete
    // one-byte shifter playback so the steady post-playback level is observed.
    asm.delay_nops(570);
    asm.marker(7); // post-playback DMC output level and sample-end IRQ status

    // Disable DMC (and clear its IRQ) while keeping the other four channels on.
    asm.apu_write(0x4015, 0x0F);
    asm.delay_nops(10);
    asm.marker(8); // DMC IRQ cleared, output level preserved

    // Switch noise to short mode, preserving the current LFSR state, and let
    // several short-mode clocks run before the final CPU-emitted reads.
    asm.apu_write(0x400E, 0x84);
    asm.delay_nops(30);

    // Emit CPU-emitted status and CPU test-mode output reads through normal LDA.
    asm.apu_read_4015();
    asm.apu_test_mode_read(0x4018); // pulse1.output | pulse2.output<<4
    asm.apu_test_mode_read(0x4019); // triangle.output | noise.output<<4
    asm.apu_test_mode_read(0x401A); // dmc.output_level

    asm.marker(9); // final checkpoint (adapter writes summary and stops)
    let halt = asm.current_address();
    asm.jmp_abs(halt);

    if asm.code.len() > IRQ_HANDLER_OFFSET {
        return Err(format!(
            "probe code {} bytes overlaps reserved handler offset {}",
            asm.code.len(),
            IRQ_HANDLER_OFFSET
        ));
    }

    let sample_offset = usize::from(SAMPLE_ADDRESS - CODE_BASE);
    if sample_offset < asm.code.len() || sample_offset >= PRG_SIZE {
        return Err("sample address overlaps probe code or is outside PRG".to_string());
    }

    let mut prg = vec![0u8; PRG_SIZE];
    prg[..asm.code.len()].copy_from_slice(&asm.code);
    prg[IRQ_HANDLER_OFFSET] = 0x40; // RTI; interrupts are never enabled by the probe
    let irq_handler = CODE_BASE + IRQ_HANDLER_OFFSET as u16;
    let [irq_lo, irq_hi] = irq_handler.to_le_bytes();
    prg[0x3FFA] = irq_lo; // NMI vector
    prg[0x3FFB] = irq_hi;
    prg[0x3FFC] = CODE_BASE as u8; // RESET vector -> $C000
    prg[0x3FFD] = (CODE_BASE >> 8) as u8;
    prg[0x3FFE] = irq_lo; // IRQ vector
    prg[0x3FFF] = irq_hi;
    prg[sample_offset] = SAMPLE_BYTE;

    let mut rom = Vec::with_capacity(16 + PRG_SIZE + CHR_SIZE);
    rom.extend_from_slice(b"NES\x1A");
    rom.push(1); // 1 x 16 KiB PRG
    rom.push(1); // 1 x 8 KiB CHR
    rom.push(0x01); // mapper 0 low nibble, vertical mirroring
    rom.push(0x00); // mapper 0 high nibble, no trainers/battery
    rom.extend_from_slice(&[0u8; 8]);
    rom.extend_from_slice(&prg);
    rom.extend_from_slice(&vec![0u8; CHR_SIZE]);
    Ok(rom)
}

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let output = args
        .next()
        .unwrap_or_else(|| "m2_mesence_probe_v1.nes".to_string());
    if args.next().is_some() {
        eprintln!("usage: gen_probe_rom [output.nes]");
        return ExitCode::FAILURE;
    }
    match build_rom() {
        Ok(rom) => match fs::write(&output, &rom) {
            Ok(()) => {
                println!("wrote {} bytes to {output}", rom.len());
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("failed to write {output}: {error}");
                ExitCode::FAILURE
            }
        },
        Err(error) => {
            eprintln!("failed to generate probe ROM: {error}");
            ExitCode::FAILURE
        }
    }
}
