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
    AnalysisStage, BaseApuModel, DmcInstrument, DriverProfile, DriverRef, EffectEvent,
    EffectOperand, Instrument, InstrumentId, InstrumentParameters, LengthPolicy, MacroSequence,
    NoiseInstrument, NoteValue, Pattern, PatternId, Project, PulseInstrument, PulseVolumeMode,
    RowIndex, RuleId, RuleLayer, SampleId, SectionId, Severity, Song, SongId, TriangleInstrument,
    VolumeOperation, convert_pulse_note, convert_triangle_note, validate_against_driver,
    validate_integrity,
};
use nes_hardware::{Channel, Region, cpu_clock_rate};
use sha2::{Digest, Sha256};

use crate::command::{PreviewNoteCommand, PreviewRegisterWrite, PreviewWrites};
use crate::effect::{EffectExecution, EffectExecutionRegistry};
use crate::timeline::{Timeline, TimelineBuilder};

/// Provisional compiler/effect contract version.
///
/// Version 2 preserves song sections beyond selected loop boundaries and uses
/// the engine effect execution registry/driver profile contract.
pub const COMPILER_VERSION: u32 = 2;

/// Compilation options.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CompileOptions {
    /// Override the standard/custom song refresh rate.
    pub refresh_hz: Option<u32>,
}

/// One song compilation request.
///
/// The exact resolved `DriverProfile` is injected by the caller; the compiler
/// performs no hidden driver lookup. Driver profile content/effect mapping
/// remains provisional per the recorded owner decisions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompilationRequest {
    /// Project revision the caller compiled against.
    pub project_revision: u64,
    /// Song to compile.
    pub song: SongId,
    /// Resolved exact driver capability profile.
    pub driver: DriverProfile,
    /// Compiler options.
    pub options: CompileOptions,
}

impl CompilationRequest {
    /// Construct a request bound to the project's current revision.
    pub fn new(project: &Project, song: SongId, driver: DriverProfile) -> Self {
        Self {
            project_revision: project.metadata.revision,
            song,
            driver,
            options: CompileOptions::default(),
        }
    }

    /// Construct a request with explicit compiler options.
    pub fn with_options(
        project: &Project,
        song: SongId,
        driver: DriverProfile,
        options: CompileOptions,
    ) -> Self {
        Self {
            project_revision: project.metadata.revision,
            song,
            driver,
            options,
        }
    }
}

/// Immutable content/version/provenance identity for a compiled song.
///
/// This identity covers the canonical project revision/song/region/refresh,
/// the timeline content hash, the exact injected driver profile content, and
/// the effect execution registry version/content. Driver source/binary hashes
/// are recorded as `None`: no approved target driver artifact exists yet, and
/// the compiler must not fabricate export provenance. It is therefore still
/// not a target/export cache key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompilationIdentity {
    /// Project revision at compilation time.
    pub project_revision: u64,
    /// Compiler version.
    pub compiler_version: u32,
    /// Effect execution registry version.
    pub effect_registry_version: u32,
    /// Deterministic effect execution registry content hash.
    pub effect_registry_hash: [u8; 32],
    /// Hardware model.
    pub hardware_model: BaseApuModel,
    /// Selected driver reference.
    pub driver: DriverRef,
    /// Injected driver capability-profile version.
    pub driver_profile_version: u32,
    /// Deterministic injected driver-profile content hash.
    pub driver_profile_hash: [u8; 32],
    /// Driver source hash, when an approved export/driver artifact provides it.
    pub driver_source_hash: Option<[u8; 32]>,
    /// Driver binary hash, when an approved export/driver artifact provides it.
    pub driver_binary_hash: Option<[u8; 32]>,
    /// Timeline content hash.
    pub timeline_hash: [u8; 32],
    /// Full identity hash.
    pub content_hash: [u8; 32],
}

/// Non-identity compilation metadata returned with a successful snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledMetadata {
    /// Source song identity.
    pub song: SongId,
    /// Hardware region.
    pub region: Region,
    /// Resolved music refresh rate in Hz.
    pub refresh_hz: u32,
    /// Full compiled song duration in CPU cycles (including sections after a
    /// selected loop boundary).
    pub duration_cycles: u64,
    /// Selected loop range `[start, end)`, when the song declares a representable
    /// loop.
    pub loop_range: Option<(u64, u64)>,
    /// Compiler version.
    pub compiler_version: u32,
    /// Effect execution registry version.
    pub effect_registry_version: u32,
    /// Injected driver profile version.
    pub driver_profile_version: u32,
    /// Non-fatal compiler diagnostics (strict failures return an error).
    pub diagnostics: Vec<nes_domain::Diagnostic>,
}

/// Compiled song with an immutable timeline and non-blocking diagnostics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledSong {
    identity: CompilationIdentity,
    metadata: CompiledMetadata,
    timeline: Timeline,
}

impl CompiledSong {
    /// Compilation identity.
    pub fn identity(&self) -> &CompilationIdentity {
        &self.identity
    }

    /// Compilation metadata.
    pub fn metadata(&self) -> &CompiledMetadata {
        &self.metadata
    }

    /// Immutable register-log timeline.
    pub fn timeline(&self) -> &Timeline {
        &self.timeline
    }

    /// Full compiled song duration in CPU cycles.
    pub fn duration_cycles(&self) -> u64 {
        self.metadata.duration_cycles
    }

    /// Selected loop range, when present.
    pub fn loop_range(&self) -> Option<(u64, u64)> {
        self.metadata.loop_range
    }

    /// Compiler diagnostics (warnings; strict failures return an error).
    pub fn diagnostics(&self) -> &[nes_domain::Diagnostic] {
        &self.metadata.diagnostics
    }

    /// Source song identity.
    pub fn song(&self) -> SongId {
        self.metadata.song
    }

    /// Hardware region.
    pub fn region(&self) -> Region {
        self.metadata.region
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
    /// Effect is not in the injected effect execution registry.
    #[error("effect `{id}` is not supported by compiler {COMPILER_VERSION}")]
    UnsupportedEffect {
        /// Effect ID.
        id: String,
    },
    /// Effect operand does not match the registered effect descriptor.
    #[error("effect `{id}` has an unsupported operand")]
    UnsupportedEffectOperand {
        /// Effect ID.
        id: String,
    },
    /// Effect is structurally registered but not applicable to the channel.
    #[error("effect `{id}` does not apply to {channel}")]
    EffectChannelUnsupported {
        /// Effect ID.
        id: String,
        /// Channel that contained the effect.
        channel: Channel,
    },
    /// An effect requiring an active channel instrument had none.
    #[error("effect `{id}` requires an active instrument on {channel}")]
    EffectRequiresInstrument {
        /// Effect ID.
        id: String,
        /// Target channel.
        channel: Channel,
    },
    /// Request revision does not match the project revision.
    #[error("request revision {requested} does not match project revision {actual}")]
    RevisionMismatch {
        /// Revision supplied by the request.
        requested: u64,
        /// Current project revision.
        actual: u64,
    },
    /// Injected driver profile does not describe the project's selected driver.
    #[error(
        "driver profile `{profile_id}` version `{profile_version}` does not match project driver `{project_id}` version `{project_version}`"
    )]
    DriverMismatch {
        /// Profile driver ID.
        profile_id: String,
        /// Profile driver version.
        profile_version: String,
        /// Project-selected driver ID.
        project_id: String,
        /// Project-selected driver version.
        project_version: String,
    },
    /// Project is incompatible with the injected driver capability profile.
    #[error("project is not representable by the injected driver profile")]
    DriverValidation {
        /// Driver diagnostics.
        report: nes_domain::ValidationReport,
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

/// Direct-APU note-preview encoding failure.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum PreviewError {
    /// Instrument does not exist in the project.
    #[error("instrument {} does not exist", .instrument.0)]
    InstrumentMissing {
        /// Requested instrument.
        instrument: InstrumentId,
    },
    /// Instrument family does not target the requested channel.
    #[error("instrument {} does not support {channel}", .instrument.0)]
    InstrumentChannelUnsupported {
        /// Requested instrument.
        instrument: InstrumentId,
        /// Requested channel.
        channel: Channel,
    },
    /// Note value is not compatible with the requested preview channel.
    #[error("note value is not compatible with preview channel {channel}")]
    NoteChannelUnsupported {
        /// Requested channel.
        channel: Channel,
    },
    /// Chromatic note cannot be represented by the selected channel/region.
    #[error("note is not representable on preview channel {channel}")]
    NoteOutOfRange {
        /// Requested channel.
        channel: Channel,
    },
    /// DMC note preview is not supported by the A1 preview path.
    #[error("DMC note preview is not supported")]
    DmcPreviewUnsupported,
    /// Bounded preview register-write storage overflowed.
    #[error("preview register-write capacity exceeded")]
    WriteCapacityExceeded,
}

/// Encode a bounded direct-APU preview note command from canonical project data.
///
/// This reuses the canonical compiler's instrument/note-timer/register encoding
/// and produces precompiled register writes for the engine preview APU. It does
/// not compile patterns, invoke the target driver, or claim export parity. DMC
/// preview is intentionally unsupported in the A1 slice and returns
/// [`PreviewError::DmcPreviewUnsupported`].
pub fn preview_note_command(
    project: &Project,
    channel: Channel,
    instrument: InstrumentId,
    note: &NoteValue,
) -> Result<PreviewNoteCommand, PreviewError> {
    let instrument_ref = project
        .instruments
        .iter()
        .find(|candidate| candidate.id == instrument)
        .ok_or(PreviewError::InstrumentMissing { instrument })?;
    if !instrument_ref.parameters.supports_channel(channel) {
        return Err(PreviewError::InstrumentChannelUnsupported {
            instrument,
            channel,
        });
    }
    if matches!(channel, Channel::Dmc) || matches!(note, NoteValue::Dmc { .. }) {
        return Err(PreviewError::DmcPreviewUnsupported);
    }
    let region = project.hardware.model.region();
    let mut note_on = PreviewWrites::empty();
    let mut note_off = PreviewWrites::empty();
    push_preview_write(&mut note_on, 0x4015, preview_channel_enable_bit(channel))?;
    match (channel, &instrument_ref.parameters, note) {
        (
            Channel::Pulse1 | Channel::Pulse2,
            InstrumentParameters::Pulse { instrument: pulse },
            NoteValue::Chromatic { midi },
        ) => {
            let timer = convert_pulse_note(region, *midi)
                .timer
                .ok_or(PreviewError::NoteOutOfRange { channel })?;
            let base =
                pulse_base(channel).ok_or(PreviewError::NoteChannelUnsupported { channel })?;
            let length_bits = length_high(&pulse.length);
            push_preview_write(&mut note_on, base, pulse_control_value(pulse, None, None))?;
            push_preview_write(&mut note_on, base + 1, pulse_sweep_value(pulse))?;
            let (low_address, high_address) =
                timer_addresses(channel).ok_or(PreviewError::NoteChannelUnsupported { channel })?;
            push_preview_write(&mut note_on, low_address, timer_low(timer))?;
            push_preview_write(&mut note_on, high_address, timer_high(timer, length_bits))?;
            push_preview_write(&mut note_off, base, pulse_cut_value(Some(instrument_ref)))?;
        }
        (
            Channel::Triangle,
            InstrumentParameters::Triangle {
                instrument: triangle,
            },
            NoteValue::Chromatic { midi },
        ) => {
            let timer = convert_triangle_note(region, *midi)
                .timer
                .ok_or(PreviewError::NoteOutOfRange { channel })?;
            let length_bits = length_high(&triangle.length);
            push_preview_write(&mut note_on, 0x4008, triangle_control_value(triangle))?;
            let (low_address, high_address) =
                timer_addresses(channel).ok_or(PreviewError::NoteChannelUnsupported { channel })?;
            push_preview_write(&mut note_on, low_address, timer_low(timer))?;
            push_preview_write(&mut note_on, high_address, timer_high(timer, length_bits))?;
            push_preview_write(&mut note_off, 0x4008, triangle_cut_value())?;
        }
        (
            Channel::Noise,
            InstrumentParameters::Noise { instrument: noise },
            NoteValue::Noise { period },
        ) => {
            let length_bits = length_high(&noise.length);
            push_preview_write(&mut note_on, 0x400C, noise_control_value(noise, None))?;
            push_preview_write(&mut note_on, 0x400E, noise_period_value(noise, period.0))?;
            push_preview_write(&mut note_on, 0x400F, length_bits)?;
            push_preview_write(&mut note_off, 0x400C, noise_cut_value())?;
        }
        _ => return Err(PreviewError::NoteChannelUnsupported { channel }),
    }
    Ok(PreviewNoteCommand {
        channel,
        instrument,
        note_on,
        note_off,
    })
}

fn push_preview_write(
    writes: &mut PreviewWrites,
    address: u16,
    value: u8,
) -> Result<(), PreviewError> {
    if writes.push(PreviewRegisterWrite { address, value }) {
        Ok(())
    } else {
        Err(PreviewError::WriteCapacityExceeded)
    }
}

fn preview_channel_enable_bit(channel: Channel) -> u8 {
    1u8 << channel.index()
}

/// Compile one song from a project and its converted/source asset bytes.
pub fn compile_song(
    project: &Project,
    request: CompilationRequest,
    effects: &EffectExecutionRegistry,
    assets: &BTreeMap<String, Vec<u8>>,
) -> Result<CompiledSong, CompileError> {
    let report = validate_integrity(project);
    if !report.is_valid() {
        return Err(CompileError::InvalidProject { report });
    }
    if request.project_revision != project.metadata.revision {
        return Err(CompileError::RevisionMismatch {
            requested: request.project_revision,
            actual: project.metadata.revision,
        });
    }
    if request.driver.reference != project.export.driver {
        return Err(CompileError::DriverMismatch {
            profile_id: request.driver.reference.id.clone(),
            profile_version: request.driver.reference.version.clone(),
            project_id: project.export.driver.id.clone(),
            project_version: project.export.driver.version.clone(),
        });
    }
    let driver_report = validate_against_driver(project, &request.driver);
    if driver_report.error_count() > 0 {
        return Err(CompileError::DriverValidation {
            report: driver_report,
        });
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
        effects,
        dmc_samples,
        dmc_memory,
        builder: Timeline::builder(region),
        diagnostics: Vec::new(),
        enabled_bits: 0x0F,
        timers: [0; 5],
        length_bits: [0; 5],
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
    let duration_cycles = compiler.current_cycle;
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
        // Preserve the complete song timeline; the engine context restricts
        // looping to [start, end) and keeps later sections available when
        // looping is disabled or the playback scope changes.
        builder.loop_range(start, end);
    }
    let timeline = builder
        .build()
        .map_err(|_| CompileError::TimelineOverflow)?;
    let timeline_hash = timeline.content_hash();
    let driver_profile_hash = driver_profile_hash(&request.driver);
    let effect_registry_hash = effects.content_hash();
    let driver_source_hash = None;
    let driver_binary_hash = None;
    let content_hash = identity_hash(IdentityInput {
        project_revision: project.metadata.revision,
        song: request.song,
        region,
        refresh_hz,
        compiler_version: COMPILER_VERSION,
        effect_registry_version: effects.version(),
        effect_registry_hash,
        hardware_model: project.hardware.model,
        driver: &request.driver.reference,
        driver_profile_version: request.driver.profile_version,
        driver_profile_hash,
        driver_source_hash,
        driver_binary_hash,
        timeline_hash,
    });
    let identity = CompilationIdentity {
        project_revision: project.metadata.revision,
        compiler_version: COMPILER_VERSION,
        effect_registry_version: effects.version(),
        effect_registry_hash,
        hardware_model: project.hardware.model,
        driver: request.driver.reference.clone(),
        driver_profile_version: request.driver.profile_version,
        driver_profile_hash,
        driver_source_hash,
        driver_binary_hash,
        timeline_hash,
        content_hash,
    };
    let metadata = CompiledMetadata {
        song: request.song,
        region,
        refresh_hz,
        duration_cycles,
        loop_range: timeline.loop_range(),
        compiler_version: COMPILER_VERSION,
        effect_registry_version: effects.version(),
        driver_profile_version: request.driver.profile_version,
        diagnostics,
    };
    Ok(CompiledSong {
        identity,
        metadata,
        timeline,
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
    effects: &'a EffectExecutionRegistry,
    dmc_samples: BTreeMap<SampleId, CompiledDmcSample>,
    dmc_memory: Option<crate::timeline::DmcMemoryImage>,
    builder: TimelineBuilder,
    diagnostics: Vec<nes_domain::Diagnostic>,
    enabled_bits: u8,
    timers: [u16; 5],
    length_bits: [u8; 5],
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
                            self.apply_effects(&effects, channel, tick == 0)?;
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
        let value = match volume {
            VolumeOperation::Set { value } => *value,
            VolumeOperation::DriverOffset { .. } => {
                // Driver-level relative volume has no canonical direct-engine
                // register mapping in the current provisional contract. Make
                // the omission explicit instead of silently approximating it.
                self.diagnostics.push(diagnostic(
                    "COMPILER-VOLUME-DRIVER-OFFSET",
                    "driver-level relative volume operation has no strict direct-engine mapping and was ignored",
                ));
                return Ok(());
            }
        };
        match channel {
            Channel::Pulse1 | Channel::Pulse2 => {
                if let Some(InstrumentParameters::Pulse { instrument: pulse }) =
                    instrument.map(|instrument| &instrument.parameters)
                {
                    self.write_pulse_control(channel, pulse, Some(value), None);
                }
            }
            Channel::Noise => {
                if let Some(InstrumentParameters::Noise { instrument: noise }) =
                    instrument.map(|instrument| &instrument.parameters)
                {
                    self.write_noise_control(noise, Some(value));
                }
            }
            Channel::Triangle | Channel::Dmc => {}
        }
        Ok(())
    }

    fn cut(&mut self, channel: Channel, instrument: Option<&Instrument>) {
        match channel {
            Channel::Pulse1 | Channel::Pulse2 => {
                let base = pulse_base(channel).unwrap_or(0x4000);
                self.builder
                    .write(self.current_cycle, base, pulse_cut_value(instrument));
            }
            Channel::Noise => {
                self.builder
                    .write(self.current_cycle, 0x400C, noise_cut_value());
            }
            Channel::Triangle => {
                self.builder
                    .write(self.current_cycle, 0x4008, triangle_cut_value());
            }
            Channel::Dmc => {
                self.enabled_bits &= !0x10;
                self.builder
                    .write(self.current_cycle, 0x4015, self.enabled_bits);
            }
        }
    }

    fn write_pulse(&mut self, channel: Channel, pulse: &PulseInstrument, timer: u16) {
        let base = pulse_base(channel).unwrap_or(0x4000);
        self.length_bits[channel.index()] = length_high(&pulse.length);
        self.write_pulse_control(channel, pulse, None, None);
        self.builder
            .write(self.current_cycle, base + 1, pulse_sweep_value(pulse));
        self.write_channel_timer(channel, timer);
    }

    fn write_pulse_control(
        &mut self,
        channel: Channel,
        pulse: &PulseInstrument,
        volume_override: Option<u8>,
        duty_override: Option<u8>,
    ) {
        let address = pulse_base(channel).unwrap_or(0x4000);
        let value = pulse_control_value(pulse, volume_override, duty_override);
        self.builder.write(self.current_cycle, address, value);
    }

    fn write_triangle(&mut self, triangle: &TriangleInstrument, timer: u16) {
        self.length_bits[Channel::Triangle.index()] = length_high(&triangle.length);
        let value = triangle_control_value(triangle);
        self.builder.write(self.current_cycle, 0x4008, value);
        self.write_channel_timer(Channel::Triangle, timer);
    }

    fn write_noise(&mut self, noise: &NoiseInstrument, period: u8) {
        self.write_noise_control(noise, None);
        self.builder.write(
            self.current_cycle,
            0x400E,
            noise_period_value(noise, period),
        );
        self.builder
            .write(self.current_cycle, 0x400F, length_high(&noise.length));
    }

    fn write_noise_control(&mut self, noise: &NoiseInstrument, override_volume: Option<u8>) {
        let value = noise_control_value(noise, override_volume);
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

    /// Write the low timer byte and the combined high-timer/length register.
    ///
    /// On NES pulse/triangle channels the high timer byte shares its register
    /// with the length-counter load index. Reusing the channel's loaded length
    /// bits avoids clearing the length load value on pitch updates.
    fn write_channel_timer(&mut self, channel: Channel, timer: u16) {
        let Some((low_address, high_address)) = timer_addresses(channel) else {
            return;
        };
        let low = timer_low(timer);
        let high = timer_high(timer, self.length_bits[channel.index()]);
        self.builder.write(self.current_cycle, low_address, low);
        self.builder.write(self.current_cycle, high_address, high);
    }

    /// Apply effects through the injected execution registry.
    ///
    /// Effect content/semantics remain provisional per the Milestone 1 owner
    /// decisions; unknown effects, operand mismatches, and channel mismatches
    /// fail closed. `Sustained` effects execute on every tick of the row;
    /// `Immediate`/`OneShot` effects execute only on the row trigger tick.
    fn apply_effects(
        &mut self,
        effects: &[EffectEvent],
        channel: Channel,
        first_tick: bool,
    ) -> Result<(), CompileError> {
        for effect in effects {
            let descriptor = self.effects.get(&effect.effect).cloned().ok_or_else(|| {
                CompileError::UnsupportedEffect {
                    id: effect.effect.0.clone(),
                }
            })?;
            if !descriptor.spec.operand.matches(&effect.operand) {
                return Err(CompileError::UnsupportedEffectOperand {
                    id: effect.effect.0.clone(),
                });
            }
            if !descriptor.spec.channels.contains(&channel) {
                return Err(CompileError::EffectChannelUnsupported {
                    id: effect.effect.0.clone(),
                    channel,
                });
            }
            if !first_tick && !matches!(descriptor.spec.timing, nes_domain::EffectTiming::Sustained)
            {
                continue;
            }
            match descriptor.execution {
                EffectExecution::PitchSlideUp
                | EffectExecution::PitchSlideDown
                | EffectExecution::PitchBend => {
                    let delta = match descriptor.execution {
                        EffectExecution::PitchSlideUp => match &effect.operand {
                            EffectOperand::Byte(value) => i32::from(*value),
                            _ => {
                                return Err(CompileError::UnsupportedEffectOperand {
                                    id: effect.effect.0.clone(),
                                });
                            }
                        },
                        EffectExecution::PitchSlideDown => match &effect.operand {
                            EffectOperand::Byte(value) => -i32::from(*value),
                            _ => {
                                return Err(CompileError::UnsupportedEffectOperand {
                                    id: effect.effect.0.clone(),
                                });
                            }
                        },
                        EffectExecution::PitchBend => match &effect.operand {
                            EffectOperand::Signed(value) => i32::from(*value),
                            _ => {
                                return Err(CompileError::UnsupportedEffectOperand {
                                    id: effect.effect.0.clone(),
                                });
                            }
                        },
                        _ => unreachable!(),
                    };
                    let current = i32::from(self.timers[channel.index()]);
                    let next = (current + delta).clamp(0, 0x07FF) as u16;
                    self.timers[channel.index()] = next;
                    self.write_channel_timer(channel, next);
                }
                EffectExecution::SetVolume => {
                    let EffectOperand::Byte(value) = &effect.operand else {
                        return Err(CompileError::UnsupportedEffectOperand {
                            id: effect.effect.0.clone(),
                        });
                    };
                    let instrument = self.active_instruments[channel.index()]
                        .and_then(|id| self.instruments.get(&id).copied());
                    let compatible = matches!(
                        (channel, instrument.map(|instrument| &instrument.parameters)),
                        (
                            Channel::Pulse1 | Channel::Pulse2,
                            Some(InstrumentParameters::Pulse { .. })
                        ) | (Channel::Noise, Some(InstrumentParameters::Noise { .. }))
                    );
                    if !compatible {
                        return Err(CompileError::EffectRequiresInstrument {
                            id: effect.effect.0.clone(),
                            channel,
                        });
                    }
                    self.compile_volume(
                        channel,
                        &VolumeOperation::Set { value: *value },
                        instrument,
                    )?;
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
        if offset == 0 && arpeggio.is_none() && pitch.is_none() {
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
        self.write_channel_timer(channel, timer);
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
    let mut memory: Vec<(SampleId, u16, Vec<u8>)> = Vec::new();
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
        let length_register = (byte_len - 1) / 16;
        if length_register > u32::from(u8::MAX) {
            return Err(CompileError::DmcEncoding { sample: sample.id });
        }
        let placement = variant
            .placements
            .first()
            .ok_or(CompileError::DmcPlacementMissing { sample: sample.id })?;
        if placement.cpu_address < 0xC000
            || placement.cpu_address > 0xFFC0
            || placement.cpu_address & 0x3F != 0
        {
            return Err(CompileError::DmcEncoding { sample: sample.id });
        }
        samples.insert(
            sample.id,
            CompiledDmcSample {
                address: placement.cpu_address,
                length_register: length_register as u8,
            },
        );
        memory.push((sample.id, placement.cpu_address, bytes.clone()));
    }
    let dmc_memory = if memory.is_empty() {
        None
    } else {
        let min = memory
            .iter()
            .map(|(_, address, _)| *address)
            .min()
            .unwrap_or(0xC000);
        let max = memory
            .iter()
            .map(|(_, address, bytes)| *address as u32 + bytes.len() as u32)
            .max()
            .unwrap_or(u32::from(min));
        let len = usize::try_from(max.saturating_sub(u32::from(min)))
            .map_err(|_| CompileError::TimelineOverflow)?;
        let mut image = vec![0u8; len];
        let mut filled = vec![false; len];
        for (sample, address, bytes) in memory {
            let offset = usize::from(address.saturating_sub(min));
            let end = offset + bytes.len();
            if end > image.len() {
                return Err(CompileError::DmcEncoding { sample });
            }
            if filled[offset..end].iter().any(|used| *used) {
                return Err(CompileError::DmcOverlap { sample });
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

fn pulse_base(channel: Channel) -> Option<u16> {
    match channel {
        Channel::Pulse1 => Some(0x4000),
        Channel::Pulse2 => Some(0x4004),
        _ => None,
    }
}

fn timer_addresses(channel: Channel) -> Option<(u16, u16)> {
    match channel {
        Channel::Pulse1 => Some((0x4002, 0x4003)),
        Channel::Pulse2 => Some((0x4006, 0x4007)),
        Channel::Triangle => Some((0x400A, 0x400B)),
        _ => None,
    }
}

fn timer_low(timer: u16) -> u8 {
    (timer & 0xFF) as u8
}

fn timer_high(timer: u16, length_bits: u8) -> u8 {
    ((timer >> 8) & 0x07) as u8 | length_bits
}

fn pulse_sweep_value(pulse: &PulseInstrument) -> u8 {
    pulse.sweep.as_ref().map_or(0, |sweep| {
        (u8::from(sweep.enabled) << 7)
            | (sweep.period << 4)
            | (u8::from(sweep.negate) << 3)
            | sweep.shift
    })
}

fn pulse_control_value(
    pulse: &PulseInstrument,
    volume_override: Option<u8>,
    duty_override: Option<u8>,
) -> u8 {
    let (constant, low, envelope_loop) = match &pulse.volume_mode {
        PulseVolumeMode::Constant { volume } => (true, *volume, false),
        PulseVolumeMode::HardwareEnvelope { settings } => (false, settings.period, settings.looped),
        PulseVolumeMode::DriverSequence => (true, 15, false),
    };
    let (constant, low) = volume_override.map_or((constant, low), |value| (true, value));
    let halt = pulse.length.halt || envelope_loop;
    let duty = duty_override.unwrap_or(pulse.duty.0) & 0x03;
    (duty << 6) | (u8::from(halt) << 5) | (u8::from(constant) << 4) | (low & 0x0F)
}

fn pulse_cut_value(instrument: Option<&Instrument>) -> u8 {
    let duty = match instrument.map(|instrument| &instrument.parameters) {
        Some(InstrumentParameters::Pulse { instrument }) => instrument.duty.0,
        _ => 2,
    };
    (duty << 6) | 0x10
}

fn triangle_control_value(triangle: &TriangleInstrument) -> u8 {
    (u8::from(triangle.control) << 7) | (triangle.linear_counter & 0x7F)
}

fn triangle_cut_value() -> u8 {
    0x00
}

fn noise_period_value(noise: &NoiseInstrument, period: u8) -> u8 {
    let mode = match noise.mode {
        nes_domain::NoiseMode::Normal => 0,
        nes_domain::NoiseMode::Short => 1,
    };
    (mode << 7) | (period & 0x0F)
}

fn noise_control_value(noise: &NoiseInstrument, override_volume: Option<u8>) -> u8 {
    let (constant, low, envelope_loop) = match &noise.volume_mode {
        nes_domain::NoiseVolumeMode::Constant { volume } => (true, *volume, false),
        nes_domain::NoiseVolumeMode::HardwareEnvelope { settings } => {
            (false, settings.period, settings.looped)
        }
        nes_domain::NoiseVolumeMode::DriverSequence => (true, 15, false),
    };
    let (constant, low) = override_volume.map_or((constant, low), |value| (true, value));
    let halt = noise.length.halt || envelope_loop;
    (u8::from(halt) << 5) | (u8::from(constant) << 4) | (low & 0x0F)
}

fn noise_cut_value() -> u8 {
    0x10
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

struct IdentityInput<'a> {
    project_revision: u64,
    song: SongId,
    region: Region,
    refresh_hz: u32,
    compiler_version: u32,
    effect_registry_version: u32,
    effect_registry_hash: [u8; 32],
    hardware_model: BaseApuModel,
    driver: &'a DriverRef,
    driver_profile_version: u32,
    driver_profile_hash: [u8; 32],
    driver_source_hash: Option<[u8; 32]>,
    driver_binary_hash: Option<[u8; 32]>,
    timeline_hash: [u8; 32],
}

fn identity_hash(input: IdentityInput<'_>) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"chipcomposer-compilation-v2\n");
    hasher.update(input.project_revision.to_le_bytes());
    hasher.update(input.song.0.to_le_bytes());
    hasher.update(input.region.as_str().as_bytes());
    hasher.update(input.refresh_hz.to_le_bytes());
    hasher.update(input.compiler_version.to_le_bytes());
    hasher.update(input.effect_registry_version.to_le_bytes());
    hasher.update(input.effect_registry_hash);
    hasher.update([hardware_model_tag(input.hardware_model)]);
    hasher.update(input.driver.id.len().to_le_bytes());
    hasher.update(input.driver.id.as_bytes());
    hasher.update(input.driver.version.len().to_le_bytes());
    hasher.update(input.driver.version.as_bytes());
    hasher.update(input.driver_profile_version.to_le_bytes());
    hasher.update(input.driver_profile_hash);
    hash_optional(&mut hasher, input.driver_source_hash);
    hash_optional(&mut hasher, input.driver_binary_hash);
    hasher.update(input.timeline_hash);
    hasher.finalize().into()
}

fn hash_optional(hasher: &mut Sha256, value: Option<[u8; 32]>) {
    match value {
        Some(value) => {
            hasher.update([1u8]);
            hasher.update(value);
        }
        None => hasher.update([0u8]),
    }
}

fn hardware_model_tag(model: BaseApuModel) -> u8 {
    match model {
        BaseApuModel::Rp2a03 => 0,
        BaseApuModel::Rp2a07 => 1,
    }
}

/// Deterministic content hash of the injected driver capability profile.
fn driver_profile_hash(profile: &DriverProfile) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"chipcomposer-driver-profile-v1\n");
    hasher.update(profile.reference.id.len().to_le_bytes());
    hasher.update(profile.reference.id.as_bytes());
    hasher.update(profile.reference.version.len().to_le_bytes());
    hasher.update(profile.reference.version.as_bytes());
    hasher.update(profile.profile_version.to_le_bytes());
    hasher.update([u8::from(profile.supports_custom_refresh)]);
    hasher.update((profile.supported_regions.len() as u64).to_le_bytes());
    for region in &profile.supported_regions {
        hasher.update(region.as_str().as_bytes());
    }
    hasher.update((profile.supported_channels.len() as u64).to_le_bytes());
    for channel in &profile.supported_channels {
        hasher.update([channel.index() as u8]);
    }
    match profile.note_range {
        Some(range) => {
            hasher.update([1u8, range.lowest().0, range.highest().0]);
        }
        None => hasher.update([0u8]),
    }
    hasher.update((profile.supported_effects.len() as u64).to_le_bytes());
    for effect in &profile.supported_effects {
        hasher.update((effect.0.len() as u64).to_le_bytes());
        hasher.update(effect.0.as_bytes());
    }
    let limits = profile.limits;
    hasher.update((limits.max_songs as u64).to_le_bytes());
    hasher.update(limits.max_pattern_rows.to_le_bytes());
    hasher.update(limits.max_orders_per_song.to_le_bytes());
    hasher.update((limits.max_instruments as u64).to_le_bytes());
    hasher.update((limits.max_samples as u64).to_le_bytes());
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
