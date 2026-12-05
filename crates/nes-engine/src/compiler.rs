//! Canonical domain-project to engine-timeline compiler.
//!
//! This is the Phase 3 prototype slice: songs, sections/order traversal,
//! grooves, channel patterns, instruments, notes, DMC samples, initial strict
//! effects, instrument macro sequences, and supported loop scopes. Checkpoint
//! and replay seek are provided by the engine context. Target-driver encoding,
//! driver-profile injection, and the full effect-execution registry remain
//! deferred and provisional per the Milestone 1 owner decisions.

use std::collections::BTreeMap;

use nes_domain::{
    AnalysisStage, BaseApuModel, DmcInstrument, DriverRef, EffectEvent, EffectOperand, Instrument,
    InstrumentId, InstrumentParameters, LengthPolicy, MacroSequence, NoteValue, Pattern, PatternId,
    Project, PulseInstrument, PulseVolumeMode, RowIndex, RuleId, RuleLayer, SampleId, SectionId,
    Severity, Song, SongId, TriangleInstrument, VolumeOperation, convert_pulse_note,
    convert_triangle_note, validate_integrity,
};
use nes_hardware::{Channel, Region, cpu_clock_rate};
use sha2::{Digest, Sha256};

use crate::timeline::{Timeline, TimelineBuilder};

/// Provisional compiler/effect contract version.
pub const COMPILER_VERSION: u32 = 1;

/// Compilation options.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CompileOptions {
    /// Override the standard/custom song refresh rate.
    pub refresh_hz: Option<u32>,
}

/// One song compilation request.
///
/// Provisional: docs16 proposes injected `DriverProfile` and effect-execution
/// registry inputs; this Phase 3 request does not yet carry them. Do not treat
/// it as the frozen consumer contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompilationRequest {
    /// Song to compile.
    pub song: SongId,
    /// Compiler options.
    pub options: CompileOptions,
}

/// Immutable content/version identity for a compiled song.
///
/// This is a provisional compiler identity, not a target/parity or export cache
/// key. It does not yet include driver-profile content, effect-execution registry
/// version, or export provenance; see the Milestone 1 remediation report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompilationIdentity {
    /// Project revision at compilation time.
    pub project_revision: u64,
    /// Compiler version.
    pub compiler_version: u32,
    /// Hardware model.
    pub hardware_model: BaseApuModel,
    /// Selected driver reference from the project.
    pub driver: DriverRef,
    /// Timeline content hash.
    pub timeline_hash: [u8; 32],
    /// Full identity hash.
    pub content_hash: [u8; 32],
}

/// Compiled song with an immutable timeline and non-blocking diagnostics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledSong {
    identity: CompilationIdentity,
    timeline: Timeline,
    duration_cycles: u64,
    diagnostics: Vec<nes_domain::Diagnostic>,
    song: SongId,
    region: Region,
}

impl CompiledSong {
    /// Compilation identity.
    pub fn identity(&self) -> &CompilationIdentity {
        &self.identity
    }

    /// Immutable register-log timeline.
    pub fn timeline(&self) -> &Timeline {
        &self.timeline
    }

    /// Total duration before an optional loop.
    pub fn duration_cycles(&self) -> u64 {
        self.duration_cycles
    }

    /// Compiler diagnostics (warnings; strict failures return an error).
    pub fn diagnostics(&self) -> &[nes_domain::Diagnostic] {
        &self.diagnostics
    }

    /// Source song identity.
    pub fn song(&self) -> SongId {
        self.song
    }

    /// Hardware region.
    pub fn region(&self) -> Region {
        self.region
    }
}

/// Compilation failure.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum CompileError {
    /// The project failed structural integrity validation.
    #[error("project integrity validation failed")]
    InvalidProject {
        /// Validation report.
        report: nes_domain::ValidationReport,
    },
    /// Song does not exist.
    #[error("song {} does not exist", song.0)]
    SongMissing {
        /// Requested song.
        song: SongId,
    },
    /// Song has no sections/orders.
    #[error("song {} has no playable sections/orders", song.0)]
    EmptySong {
        /// Requested song.
        song: SongId,
    },
    /// Pattern reference is missing or has the wrong channel.
    #[error("pattern {} is missing or has the wrong channel", pattern.0)]
    PatternInvalid {
        /// Referenced pattern.
        pattern: PatternId,
    },
    /// Instrument reference is missing or channel-incompatible.
    #[error("instrument {} is missing or channel-incompatible", instrument.0)]
    InstrumentInvalid {
        /// Referenced instrument.
        instrument: InstrumentId,
    },
    /// Note cannot be represented by the selected channel/region.
    #[error("note at pattern {} row {} is not representable", pattern.0, row.0)]
    NoteOutOfRange {
        /// Pattern.
        pattern: PatternId,
        /// Row.
        row: RowIndex,
    },
    /// Effect is not in the initial strict compiler subset.
    #[error("effect `{id}` is not supported by compiler {COMPILER_VERSION}")]
    UnsupportedEffect {
        /// Effect ID.
        id: String,
    },
    /// Effect operand does not match the supported effect.
    #[error("effect `{id}` has an unsupported operand")]
    UnsupportedEffectOperand {
        /// Effect ID.
        id: String,
    },
    /// DMC sample or required region variant is missing.
    #[error("DMC sample {} has no variant for the active region", sample.0)]
    DmcVariantMissing {
        /// Sample identity.
        sample: SampleId,
    },
    /// DMC converted bytes are missing from the supplied assets.
    #[error("DMC asset `{path}` is missing")]
    DmcAssetMissing {
        /// Asset path.
        path: String,
    },
    /// DMC placement is missing.
    #[error("DMC sample {} has no placement", sample.0)]
    DmcPlacementMissing {
        /// Sample identity.
        sample: SampleId,
    },
    /// DMC length/placement is not encodable.
    #[error("DMC sample {} is not encodable", sample.0)]
    DmcEncoding {
        /// Sample identity.
        sample: SampleId,
    },
    /// Two DMC samples overlap in the selected memory image.
    #[error("DMC sample {} overlaps another sample in memory", sample.0)]
    DmcOverlap {
        /// Sample identity.
        sample: SampleId,
    },
    /// Refresh/custom timing is invalid.
    #[error("song refresh rate is invalid")]
    InvalidRefresh,
    /// Tick accumulation overflowed.
    #[error("compiled song timeline overflowed")]
    TimelineOverflow,
}

/// Compile one song from a project and its converted/source asset bytes.
pub fn compile_song(
    project: &Project,
    request: CompilationRequest,
    assets: &BTreeMap<String, Vec<u8>>,
) -> Result<CompiledSong, CompileError> {
    let report = validate_integrity(project);
    if !report.is_valid() {
        return Err(CompileError::InvalidProject { report });
    }
    let song = project
        .songs
        .iter()
        .find(|song| song.id == request.song)
        .ok_or(CompileError::SongMissing { song: request.song })?;
    if song.sections.is_empty()
        || song
            .sections
            .iter()
            .all(|section| section.orders.is_empty())
    {
        return Err(CompileError::EmptySong { song: request.song });
    }

    let region = project.hardware.model.region();
    let refresh_hz = request
        .options
        .refresh_hz
        .or_else(|| standard_refresh(region))
        .ok_or(CompileError::InvalidRefresh)?;
    if refresh_hz == 0 {
        return Err(CompileError::InvalidRefresh);
    }
    let clock = cpu_clock_rate(region);
    let tick_denominator = u64::from(clock.denominator()) * u64::from(refresh_hz);
    if tick_denominator == 0 {
        return Err(CompileError::InvalidRefresh);
    }

    let patterns: BTreeMap<PatternId, &Pattern> = project
        .patterns
        .iter()
        .map(|pattern| (pattern.id, pattern))
        .collect();
    let instruments: BTreeMap<InstrumentId, &Instrument> = project
        .instruments
        .iter()
        .map(|instrument| (instrument.id, instrument))
        .collect();
    let (dmc_samples, dmc_memory) = compile_dmc_samples(project, region, assets)?;

    let mut compiler = Compiler {
        project,
        song,
        patterns: &patterns,
        instruments: &instruments,
        dmc_samples,
        dmc_memory,
        builder: Timeline::builder(region),
        diagnostics: Vec::new(),
        enabled_bits: 0x0F,
        timers: [0; 5],
        active_instruments: [None; 5],
        macros: std::array::from_fn(|_| None),
        row_effects: std::array::from_fn(|_| Vec::new()),
        clock_numerator: clock.numerator_hz(),
        tick_denominator,
        tick_phase: 0,
        current_cycle: 0,
        ordinal: 0,
        section_ranges: BTreeMap::new(),
        order_ranges: BTreeMap::new(),
        row_cycles: BTreeMap::new(),
    };
    compiler.run()?;
    let mut duration_cycles = compiler.current_cycle;
    let mut builder = compiler.builder;
    let mut diagnostics = compiler.diagnostics;

    if let Some(memory) = compiler.dmc_memory {
        builder.dmc_memory(memory.base_address, memory.bytes);
    }

    let loop_range = select_loop(
        song,
        &compiler.order_ranges,
        &compiler.section_ranges,
        &compiler.row_cycles,
        duration_cycles,
    );
    if !song.loops.is_empty() && loop_range.is_none() {
        diagnostics.push(diagnostic(
            "COMPILER-LOOP-UNSUPPORTED",
            "loop target could not be mapped to a compiled timeline range",
        ));
    }
    if let Some((start, end)) = loop_range
        && start < end
    {
        builder.loop_range(start, end);
        builder.truncate_after(end);
        duration_cycles = end;
    }
    let timeline = builder
        .build()
        .map_err(|_| CompileError::TimelineOverflow)?;
    let timeline_hash = timeline.content_hash();
    let content_hash = identity_hash(
        project.metadata.revision,
        request.song,
        region,
        refresh_hz,
        timeline_hash,
    );
    let identity = CompilationIdentity {
        project_revision: project.metadata.revision,
        compiler_version: COMPILER_VERSION,
        hardware_model: project.hardware.model,
        driver: project.export.driver.clone(),
        timeline_hash,
        content_hash,
    };
    Ok(CompiledSong {
        identity,
        timeline,
        duration_cycles,
        diagnostics,
        song: request.song,
        region,
    })
}

#[derive(Debug, Clone)]
struct MacroRuntime {
    instrument: InstrumentId,
    base_note: Option<u8>,
    tick: u64,
    release_tick: Option<u64>,
}

struct Compiler<'a> {
    project: &'a Project,
    song: &'a Song,
    patterns: &'a BTreeMap<PatternId, &'a Pattern>,
    instruments: &'a BTreeMap<InstrumentId, &'a Instrument>,
    dmc_samples: BTreeMap<SampleId, CompiledDmcSample>,
    dmc_memory: Option<crate::timeline::DmcMemoryImage>,
    builder: TimelineBuilder,
    diagnostics: Vec<nes_domain::Diagnostic>,
    enabled_bits: u8,
    timers: [u16; 5],
    active_instruments: [Option<InstrumentId>; 5],
    macros: [Option<MacroRuntime>; 5],
    row_effects: [Vec<EffectEvent>; 5],
    clock_numerator: u64,
    tick_denominator: u64,
    tick_phase: u64,
    current_cycle: u64,
    ordinal: u64,
    section_ranges: BTreeMap<SectionId, (u64, u64)>,
    order_ranges: BTreeMap<(SectionId, u32), (u64, u64)>,
    row_cycles: BTreeMap<(SectionId, u32, u32), u64>,
}

impl Compiler<'_> {
    fn run(&mut self) -> Result<(), CompileError> {
        self.builder.write(0, 0x4017, 0x40); // inhibit frame IRQ in APU-only playback
        self.builder.write(0, 0x4015, self.enabled_bits);
        for section in &self.song.sections {
            let section_start = self.current_cycle;
            for (order_index, order) in section.orders.iter().enumerate() {
                let order_start = self.current_cycle;
                for row in 0..order.row_count {
                    self.row_cycles
                        .insert((section.id, order_index as u32, row), self.current_cycle);
                    let ticks = self
                        .song
                        .timing
                        .ticks_per_row
                        .get((self.ordinal as usize) % self.song.timing.ticks_per_row.len())
                        .copied()
                        .unwrap_or(1);
                    self.ordinal = self.ordinal.saturating_add(1);
                    for tick in 0..ticks {
                        if tick == 0 {
                            for effects in &mut self.row_effects {
                                effects.clear();
                            }
                            for channel in Channel::ALL {
                                let Some(pattern_id) = order.cells[channel.index()] else {
                                    continue;
                                };
                                let pattern = self.patterns.get(&pattern_id).ok_or(
                                    CompileError::PatternInvalid {
                                        pattern: pattern_id,
                                    },
                                )?;
                                if pattern.channel != channel {
                                    return Err(CompileError::PatternInvalid {
                                        pattern: pattern_id,
                                    });
                                }
                                if row < pattern.row_count
                                    && let Some(pattern_row) = pattern
                                        .rows
                                        .iter()
                                        .find(|pattern_row| pattern_row.row.0 == row)
                                {
                                    self.compile_row(channel, pattern, pattern_row)?;
                                }
                            }
                        }
                        for channel in Channel::ALL {
                            let effects = self.row_effects[channel.index()].clone();
                            self.apply_effects(&effects, channel)?;
                        }
                        self.apply_macros()?;
                        self.advance_tick()?;
                    }
                }
                self.order_ranges.insert(
                    (section.id, order_index as u32),
                    (order_start, self.current_cycle),
                );
            }
            self.section_ranges
                .insert(section.id, (section_start, self.current_cycle));
        }
        Ok(())
    }

    fn compile_row(
        &mut self,
        channel: Channel,
        pattern: &Pattern,
        row: &nes_domain::PatternRow,
    ) -> Result<(), CompileError> {
        if let Some(instrument_id) = row.instrument {
            let instrument =
                self.instruments
                    .get(&instrument_id)
                    .ok_or(CompileError::InstrumentInvalid {
                        instrument: instrument_id,
                    })?;
            if !instrument.parameters.supports_channel(channel) {
                return Err(CompileError::InstrumentInvalid {
                    instrument: instrument_id,
                });
            }
            self.active_instruments[channel.index()] = Some(instrument_id);
            if let Some(runtime) = &mut self.macros[channel.index()] {
                runtime.instrument = instrument_id;
            }
        }
        let instrument_id = self.active_instruments[channel.index()];
        let instrument = instrument_id.and_then(|id| self.instruments.get(&id).copied());
        if let Some(note) = &row.note {
            self.compile_note(channel, note.value.clone(), instrument, pattern, row.row)?;
        }
        if let Some(volume) = &row.volume {
            self.compile_volume(channel, volume, instrument)?;
        }
        self.row_effects[channel.index()] = row.effects.clone();
        Ok(())
    }

    fn compile_note(
        &mut self,
        channel: Channel,
        value: NoteValue,
        instrument: Option<&Instrument>,
        pattern: &Pattern,
        row: RowIndex,
    ) -> Result<(), CompileError> {
        match value {
            NoteValue::Cut => {
                self.cut(channel, instrument);
                self.macros[channel.index()] = None;
                Ok(())
            }
            NoteValue::Release => {
                self.cut(channel, instrument);
                if let Some(runtime) = &mut self.macros[channel.index()] {
                    runtime.release_tick = Some(runtime.tick);
                }
                Ok(())
            }
            NoteValue::Chromatic { midi } => {
                let instrument = instrument.ok_or(CompileError::InstrumentInvalid {
                    instrument: InstrumentId(0),
                })?;
                let timer = match channel {
                    Channel::Pulse1 | Channel::Pulse2 => {
                        convert_pulse_note(self.project.hardware.model.region(), midi).timer
                    }
                    Channel::Triangle => {
                        convert_triangle_note(self.project.hardware.model.region(), midi).timer
                    }
                    _ => None,
                }
                .ok_or(CompileError::NoteOutOfRange {
                    pattern: pattern.id,
                    row,
                })?;
                self.timers[channel.index()] = timer;
                match (channel, &instrument.parameters) {
                    (
                        Channel::Pulse1 | Channel::Pulse2,
                        InstrumentParameters::Pulse { instrument },
                    ) => {
                        self.write_pulse(channel, instrument, timer);
                    }
                    (Channel::Triangle, InstrumentParameters::Triangle { instrument }) => {
                        self.write_triangle(instrument, timer);
                    }
                    _ => {
                        return Err(CompileError::InstrumentInvalid {
                            instrument: instrument.id,
                        });
                    }
                }
                self.start_macro(channel, instrument, Some(midi.0));
                Ok(())
            }
            NoteValue::Noise { period } => {
                let instrument = instrument.ok_or(CompileError::InstrumentInvalid {
                    instrument: InstrumentId(0),
                })?;
                let InstrumentParameters::Noise { instrument: noise } = &instrument.parameters
                else {
                    return Err(CompileError::InstrumentInvalid {
                        instrument: instrument.id,
                    });
                };
                self.write_noise(noise, period.0);
                self.start_macro(channel, instrument, None);
                Ok(())
            }
            NoteValue::Dmc { rate } => {
                let instrument = instrument.ok_or(CompileError::InstrumentInvalid {
                    instrument: InstrumentId(0),
                })?;
                let InstrumentParameters::Dmc { instrument: dmc } = &instrument.parameters else {
                    return Err(CompileError::InstrumentInvalid {
                        instrument: instrument.id,
                    });
                };
                self.write_dmc(dmc, rate.0)?;
                self.macros[channel.index()] = None;
                Ok(())
            }
        }
    }

    fn compile_volume(
        &mut self,
        channel: Channel,
        volume: &VolumeOperation,
        instrument: Option<&Instrument>,
    ) -> Result<(), CompileError> {
        let VolumeOperation::Set { value } = volume else {
            return Ok(());
        };
        match channel {
            Channel::Pulse1 | Channel::Pulse2 => {
                if let Some(InstrumentParameters::Pulse { instrument: pulse }) =
                    instrument.map(|instrument| &instrument.parameters)
                {
                    self.write_pulse_control(channel, pulse, Some(*value), None);
                }
            }
            Channel::Noise => {
                if let Some(InstrumentParameters::Noise { instrument: noise }) =
                    instrument.map(|instrument| &instrument.parameters)
                {
                    self.write_noise_control(noise, Some(*value));
                }
            }
            Channel::Triangle | Channel::Dmc => {}
        }
        Ok(())
    }

    fn cut(&mut self, channel: Channel, instrument: Option<&Instrument>) {
        match channel {
            Channel::Pulse1 | Channel::Pulse2 => {
                let duty = match instrument.map(|instrument| &instrument.parameters) {
                    Some(InstrumentParameters::Pulse { instrument }) => instrument.duty.0,
                    _ => 2,
                };
                self.builder.write(
                    self.current_cycle,
                    if channel == Channel::Pulse1 {
                        0x4000
                    } else {
                        0x4004
                    },
                    (duty << 6) | 0x10,
                );
            }
            Channel::Noise => {
                self.builder.write(self.current_cycle, 0x400C, 0x10);
            }
            Channel::Triangle => {
                self.builder.write(self.current_cycle, 0x4008, 0x00);
            }
            Channel::Dmc => {
                self.enabled_bits &= !0x10;
                self.builder
                    .write(self.current_cycle, 0x4015, self.enabled_bits);
            }
        }
    }

    fn write_pulse(&mut self, channel: Channel, pulse: &PulseInstrument, timer: u16) {
        let base = if channel == Channel::Pulse1 {
            0x4000
        } else {
            0x4004
        };
        self.write_pulse_control(channel, pulse, None, None);
        let sweep = pulse.sweep.as_ref();
        let sweep_value = sweep.map_or(0, |sweep| {
            (u8::from(sweep.enabled) << 7)
                | (sweep.period << 4)
                | (u8::from(sweep.negate) << 3)
                | sweep.shift
        });
        self.builder
            .write(self.current_cycle, base + 1, sweep_value);
        self.write_timer(base, timer);
        self.builder
            .write(self.current_cycle, base + 3, length_high(&pulse.length));
    }

    fn write_pulse_control(
        &mut self,
        channel: Channel,
        pulse: &PulseInstrument,
        volume_override: Option<u8>,
        duty_override: Option<u8>,
    ) {
        let (constant, low, envelope_loop) = match &pulse.volume_mode {
            PulseVolumeMode::Constant { volume } => (true, *volume, false),
            PulseVolumeMode::HardwareEnvelope { settings } => {
                (false, settings.period, settings.looped)
            }
            PulseVolumeMode::DriverSequence => (true, 15, false),
        };
        let (constant, low) = volume_override.map_or((constant, low), |value| (true, value));
        let halt = pulse.length.halt || envelope_loop;
        let duty = duty_override.unwrap_or(pulse.duty.0) & 0x03;
        let value = (duty << 6) | (u8::from(halt) << 5) | (u8::from(constant) << 4) | (low & 0x0F);
        let address = if channel == Channel::Pulse1 {
            0x4000
        } else {
            0x4004
        };
        self.builder.write(self.current_cycle, address, value);
    }

    fn write_triangle(&mut self, triangle: &TriangleInstrument, timer: u16) {
        let value = (u8::from(triangle.control) << 7) | (triangle.linear_counter & 0x7F);
        self.builder.write(self.current_cycle, 0x4008, value);
        self.write_timer(0x400A, timer);
        self.builder
            .write(self.current_cycle, 0x400B, length_high(&triangle.length));
    }

    fn write_noise(&mut self, noise: &nes_domain::NoiseInstrument, period: u8) {
        self.write_noise_control(noise, None);
        let mode = match noise.mode {
            nes_domain::NoiseMode::Normal => 0,
            nes_domain::NoiseMode::Short => 1,
        };
        self.builder
            .write(self.current_cycle, 0x400E, (mode << 7) | (period & 0x0F));
        self.builder
            .write(self.current_cycle, 0x400F, length_high(&noise.length));
    }

    fn write_noise_control(
        &mut self,
        noise: &nes_domain::NoiseInstrument,
        override_volume: Option<u8>,
    ) {
        let (constant, low, envelope_loop) = match &noise.volume_mode {
            nes_domain::NoiseVolumeMode::Constant { volume } => (true, *volume, false),
            nes_domain::NoiseVolumeMode::HardwareEnvelope { settings } => {
                (false, settings.period, settings.looped)
            }
            nes_domain::NoiseVolumeMode::DriverSequence => (true, 15, false),
        };
        let (constant, low) = override_volume.map_or((constant, low), |value| (true, value));
        let halt = noise.length.halt || envelope_loop;
        let value = (u8::from(halt) << 5) | (u8::from(constant) << 4) | (low & 0x0F);
        self.builder.write(self.current_cycle, 0x400C, value);
    }

    fn write_dmc(&mut self, instrument: &DmcInstrument, rate: u8) -> Result<(), CompileError> {
        let sample =
            self.dmc_samples
                .get(&instrument.sample)
                .ok_or(CompileError::DmcVariantMissing {
                    sample: instrument.sample,
                })?;
        let control = (u8::from(instrument.looped) << 6) | (rate & 0x0F);
        self.builder.write(self.current_cycle, 0x4010, control);
        self.builder.write(
            self.current_cycle,
            0x4011,
            instrument.initial_output.unwrap_or(64) & 0x7F,
        );
        let address_register = (sample.address.saturating_sub(0xC000) / 64) as u8;
        self.builder
            .write(self.current_cycle, 0x4012, address_register);
        self.builder
            .write(self.current_cycle, 0x4013, sample.length_register);
        self.enabled_bits &= !0x10;
        self.builder
            .write(self.current_cycle, 0x4015, self.enabled_bits);
        self.enabled_bits |= 0x10;
        self.builder
            .write(self.current_cycle, 0x4015, self.enabled_bits);
        Ok(())
    }

    fn write_timer(&mut self, base: u16, timer: u16) {
        self.builder
            .write(self.current_cycle, base + 2, (timer & 0xFF) as u8);
        self.builder
            .write(self.current_cycle, base + 3, (timer >> 8) as u8);
    }

    /// Apply the provisional initial effect subset.
    ///
    /// This is intentionally not yet an engine-owned effect-execution registry.
    /// Effect content/semantics remain provisional per the Milestone 1 owner
    /// decisions; unknown effects fail closed.
    fn apply_effects(
        &mut self,
        effects: &[EffectEvent],
        channel: Channel,
    ) -> Result<(), CompileError> {
        for effect in effects {
            match effect.effect.0.as_str() {
                "pitch.slide_up" | "pitch.slide_down" | "pitch.bend" => {
                    let delta = match &effect.operand {
                        EffectOperand::Byte(value) => i32::from(*value),
                        EffectOperand::Signed(value) => i32::from(*value),
                        _ => {
                            return Err(CompileError::UnsupportedEffectOperand {
                                id: effect.effect.0.clone(),
                            });
                        }
                    };
                    if !matches!(
                        channel,
                        Channel::Pulse1 | Channel::Pulse2 | Channel::Triangle
                    ) {
                        return Err(CompileError::UnsupportedEffect {
                            id: effect.effect.0.clone(),
                        });
                    }
                    let sign = if effect.effect.0 == "pitch.slide_down" {
                        -1
                    } else {
                        1
                    };
                    let current = i32::from(self.timers[channel.index()]);
                    let next = (current + sign * delta).clamp(0, 0x07FF) as u16;
                    self.timers[channel.index()] = next;
                    let base = match channel {
                        Channel::Pulse1 => 0x4000,
                        Channel::Pulse2 => 0x4004,
                        Channel::Triangle => 0x4008,
                        _ => unreachable!(),
                    };
                    self.write_timer(base, next);
                }
                "volume.set" => {
                    let EffectOperand::Byte(value) = &effect.operand else {
                        return Err(CompileError::UnsupportedEffectOperand {
                            id: effect.effect.0.clone(),
                        });
                    };
                    let instrument = self.active_instruments[channel.index()]
                        .and_then(|id| self.instruments.get(&id).copied());
                    self.compile_volume(
                        channel,
                        &VolumeOperation::Set { value: *value },
                        instrument,
                    )?;
                }
                _ => {
                    return Err(CompileError::UnsupportedEffect {
                        id: effect.effect.0.clone(),
                    });
                }
            }
        }
        Ok(())
    }

    fn start_macro(&mut self, channel: Channel, instrument: &Instrument, base_note: Option<u8>) {
        let sequences = &instrument.sequences;
        let has_macro = sequences.volume.is_some()
            || sequences.duty.is_some()
            || sequences.arpeggio.is_some()
            || sequences.pitch.is_some();
        self.macros[channel.index()] = has_macro.then_some(MacroRuntime {
            instrument: instrument.id,
            base_note,
            tick: 0,
            release_tick: None,
        });
    }

    fn apply_macros(&mut self) -> Result<(), CompileError> {
        for channel in Channel::ALL {
            let Some(runtime) = self.macros[channel.index()].clone() else {
                continue;
            };
            let Some(instrument) = self.instruments.get(&runtime.instrument).copied() else {
                continue;
            };
            let sequences = &instrument.sequences;
            let volume = macro_value(&sequences.volume, runtime.tick, runtime.release_tick);
            let duty = macro_value(&sequences.duty, runtime.tick, runtime.release_tick);
            let arpeggio = macro_value(&sequences.arpeggio, runtime.tick, runtime.release_tick);
            let pitch = macro_value(&sequences.pitch, runtime.tick, runtime.release_tick);

            match (channel, &instrument.parameters) {
                (Channel::Pulse1 | Channel::Pulse2, InstrumentParameters::Pulse { instrument }) => {
                    let volume = if matches!(
                        instrument.volume_mode,
                        PulseVolumeMode::HardwareEnvelope { .. }
                    ) {
                        None
                    } else {
                        volume
                    };
                    if volume.is_some() || duty.is_some() {
                        self.write_pulse_control(
                            channel,
                            instrument,
                            volume,
                            duty.map(|duty| duty.0),
                        );
                    }
                    self.apply_pitch_macro(channel, &runtime, arpeggio, pitch)?;
                }
                (Channel::Triangle, InstrumentParameters::Triangle { .. }) => {
                    self.apply_pitch_macro(channel, &runtime, arpeggio, pitch)?;
                }
                (Channel::Noise, InstrumentParameters::Noise { instrument }) => {
                    let volume = if matches!(
                        instrument.volume_mode,
                        nes_domain::NoiseVolumeMode::HardwareEnvelope { .. }
                    ) {
                        None
                    } else {
                        volume
                    };
                    if volume.is_some() {
                        self.write_noise_control(instrument, volume);
                    }
                }
                _ => {}
            }
            if let Some(runtime) = &mut self.macros[channel.index()] {
                runtime.tick = runtime.tick.saturating_add(1);
            }
        }
        Ok(())
    }

    fn apply_pitch_macro(
        &mut self,
        channel: Channel,
        runtime: &MacroRuntime,
        arpeggio: Option<nes_domain::ArpeggioStep>,
        pitch: Option<i16>,
    ) -> Result<(), CompileError> {
        let offset = i16::from(arpeggio.map_or(0, |step| step.0)) + pitch.unwrap_or(0);
        if offset == 0 {
            return Ok(());
        }
        let Some(base_note) = runtime.base_note else {
            return Ok(());
        };
        let note = i16::from(base_note) + offset;
        if !(0..=127).contains(&note) {
            return Ok(());
        }
        let note = nes_domain::MidiNote(note as u8);
        let timer = match channel {
            Channel::Pulse1 | Channel::Pulse2 => {
                convert_pulse_note(self.project.hardware.model.region(), note).timer
            }
            Channel::Triangle => {
                convert_triangle_note(self.project.hardware.model.region(), note).timer
            }
            _ => None,
        };
        let Some(timer) = timer else {
            return Ok(());
        };
        self.timers[channel.index()] = timer;
        let base = match channel {
            Channel::Pulse1 => 0x4000,
            Channel::Pulse2 => 0x4004,
            Channel::Triangle => 0x4008,
            _ => return Ok(()),
        };
        self.write_timer(base, timer);
        Ok(())
    }

    fn advance_tick(&mut self) -> Result<(), CompileError> {
        let total = self
            .tick_phase
            .checked_add(self.clock_numerator)
            .ok_or(CompileError::TimelineOverflow)?;
        let cycles = total / self.tick_denominator;
        self.tick_phase = total % self.tick_denominator;
        self.current_cycle = self
            .current_cycle
            .checked_add(cycles)
            .ok_or(CompileError::TimelineOverflow)?;
        Ok(())
    }
}

struct CompiledDmcSample {
    address: u16,
    length_register: u8,
}

fn compile_dmc_samples(
    project: &Project,
    region: Region,
    assets: &BTreeMap<String, Vec<u8>>,
) -> Result<
    (
        BTreeMap<SampleId, CompiledDmcSample>,
        Option<crate::timeline::DmcMemoryImage>,
    ),
    CompileError,
> {
    let mut samples = BTreeMap::new();
    let mut memory: Vec<(u16, Vec<u8>)> = Vec::new();
    for sample in &project.samples {
        let Some(variant) = sample
            .variants
            .iter()
            .find(|variant| variant.conversion.region == region)
        else {
            continue;
        };
        let bytes =
            assets
                .get(&variant.converted.path)
                .ok_or_else(|| CompileError::DmcAssetMissing {
                    path: variant.converted.path.clone(),
                })?;
        let byte_len = variant.converted.byte_len;
        if byte_len == 0 || byte_len as usize != bytes.len() || (byte_len - 1) % 16 != 0 {
            return Err(CompileError::DmcEncoding { sample: sample.id });
        }
        let placement = variant
            .placements
            .first()
            .ok_or(CompileError::DmcPlacementMissing { sample: sample.id })?;
        if placement.cpu_address < 0xC000 || placement.cpu_address > 0xFFC0 {
            return Err(CompileError::DmcEncoding { sample: sample.id });
        }
        samples.insert(
            sample.id,
            CompiledDmcSample {
                address: placement.cpu_address,
                length_register: ((byte_len - 1) / 16) as u8,
            },
        );
        memory.push((placement.cpu_address, bytes.clone()));
    }
    let dmc_memory = if memory.is_empty() {
        None
    } else {
        let min = memory
            .iter()
            .map(|(address, _)| *address)
            .min()
            .unwrap_or(0xC000);
        let max = memory
            .iter()
            .map(|(address, bytes)| *address as u32 + bytes.len() as u32)
            .max()
            .unwrap_or(u32::from(min));
        let len = usize::try_from(max.saturating_sub(u32::from(min)))
            .map_err(|_| CompileError::TimelineOverflow)?;
        let mut image = vec![0u8; len];
        let mut filled = vec![false; len];
        for (address, bytes) in memory {
            let offset = usize::from(address.saturating_sub(min));
            let end = offset + bytes.len();
            if end > image.len() {
                return Err(CompileError::DmcEncoding {
                    sample: SampleId(0),
                });
            }
            if filled[offset..end].iter().any(|used| *used) {
                return Err(CompileError::DmcOverlap {
                    sample: SampleId(0),
                });
            }
            filled[offset..end].fill(true);
            image[offset..end].copy_from_slice(&bytes);
        }
        Some(crate::timeline::DmcMemoryImage::new(min, image))
    };
    Ok((samples, dmc_memory))
}

fn standard_refresh(region: Region) -> Option<u32> {
    match region {
        Region::Ntsc => Some(60),
        Region::Pal => Some(50),
    }
}

fn length_high(length: &LengthPolicy) -> u8 {
    (length.index.unwrap_or(0) & 0x1F) << 3
}

fn diagnostic(rule: &str, message: impl Into<String>) -> nes_domain::Diagnostic {
    nes_domain::Diagnostic::new(
        RuleId::new(rule),
        Severity::Warning,
        RuleLayer::Driver,
        AnalysisStage::CompiledTimeline,
        message,
        None,
    )
}

fn identity_hash(
    revision: u64,
    song: SongId,
    region: Region,
    refresh_hz: u32,
    timeline_hash: [u8; 32],
) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"chipcomposer-compilation-v1\n");
    hasher.update(revision.to_le_bytes());
    hasher.update(song.0.to_le_bytes());
    hasher.update(region.as_str().as_bytes());
    hasher.update(refresh_hz.to_le_bytes());
    hasher.update(timeline_hash);
    hasher.finalize().into()
}

fn macro_value<T: Copy>(
    sequence: &Option<MacroSequence<T>>,
    tick: u64,
    release_tick: Option<u64>,
) -> Option<T> {
    let sequence = sequence.as_ref()?;
    if sequence.steps.is_empty() {
        return None;
    }
    let speed = u64::from(sequence.speed_ticks.max(1));
    let index = if let Some(release_tick) = release_tick {
        let start = sequence.release_point.unwrap_or(0) as usize;
        let offset = ((tick.saturating_sub(release_tick)) / speed) as usize;
        (start + offset).min(sequence.steps.len() - 1)
    } else {
        let raw = (tick / speed) as usize;
        if raw < sequence.steps.len() {
            raw
        } else if let Some(loop_point) = sequence.loop_point {
            let start = loop_point as usize;
            if start < sequence.steps.len() {
                let span = sequence.steps.len() - start;
                start + (raw - start) % span
            } else {
                sequence.steps.len() - 1
            }
        } else {
            sequence.steps.len() - 1
        }
    };
    sequence.steps.get(index).copied()
}

fn select_loop(
    song: &Song,
    order_ranges: &BTreeMap<(SectionId, u32), (u64, u64)>,
    section_ranges: &BTreeMap<SectionId, (u64, u64)>,
    row_cycles: &BTreeMap<(SectionId, u32, u32), u64>,
    song_end: u64,
) -> Option<(u64, u64)> {
    for loop_point in &song.loops {
        if let nes_domain::LoopScope::Order { section, order } = &loop_point.scope
            && let Some((_, end)) = order_ranges.get(&(*section, *order))
            && let Some(start) = row_cycles.get(&(
                loop_point.target.section,
                loop_point.target.order,
                loop_point.target.row.0,
            ))
        {
            return Some((*start, *end));
        }
    }
    for loop_point in &song.loops {
        if let nes_domain::LoopScope::Section { section } = &loop_point.scope
            && let Some((_, end)) = section_ranges.get(section)
            && let Some(start) = row_cycles.get(&(
                loop_point.target.section,
                loop_point.target.order,
                loop_point.target.row.0,
            ))
        {
            return Some((*start, *end));
        }
    }
    for loop_point in &song.loops {
        if matches!(loop_point.scope, nes_domain::LoopScope::Song)
            && let Some(start) = row_cycles.get(&(
                loop_point.target.section,
                loop_point.target.order,
                loop_point.target.row.0,
            ))
        {
            return Some((*start, song_end));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use nes_domain::MacroSequence;

    use super::macro_value;

    #[test]
    fn macro_value_clamps_loops_and_uses_release_point() {
        let sequence = MacroSequence {
            steps: vec![10u8, 20, 30],
            loop_point: Some(1),
            release_point: Some(2),
            speed_ticks: 2,
        };
        assert_eq!(macro_value(&Some(sequence.clone()), 0, None), Some(10));
        assert_eq!(macro_value(&Some(sequence.clone()), 2, None), Some(20));
        assert_eq!(macro_value(&Some(sequence.clone()), 4, None), Some(30));
        assert_eq!(macro_value(&Some(sequence.clone()), 6, None), Some(20));
        assert_eq!(macro_value(&Some(sequence), 8, Some(6)), Some(30));
    }
}
