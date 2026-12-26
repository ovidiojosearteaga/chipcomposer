//! Engine-owned effect execution registry.
//!
//! Domain effect records describe *stored intent* (`EffectSpec` metadata in
//! `nes-domain`). This registry supplies the explicit, versioned execution
//! behavior used by the canonical compiler. Effect IDs are not hardcoded in
//! the compiler; adding an effect requires inserting a descriptor here and
//! wiring a supported `EffectExecution` variant.
//!
//! Effect content and driver mappings remain provisional per the recorded
//! owner decisions. Unknown effect IDs fail closed at compile time.

use std::collections::{BTreeMap, BTreeSet};

use nes_domain::{EffectId, EffectOperandKind, EffectSpec, EffectTiming};
use nes_hardware::Channel;
use sha2::{Digest, Sha256};

/// Version of the provisional built-in effect execution registry.
pub const EFFECT_EXECUTION_REGISTRY_VERSION: u32 = 1;

/// Explicit execution behavior for one registered effect.
///
/// The compiler dispatches on this value; it never matches effect ID strings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum EffectExecution {
    /// Sustained unsigned pitch-timer increase per tick.
    PitchSlideUp,
    /// Sustained unsigned pitch-timer decrease per tick.
    PitchSlideDown,
    /// Sustained signed pitch-timer offset per tick.
    PitchBend,
    /// Immediate channel volume/control write on the row trigger tick.
    SetVolume,
}

/// One registered effect descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectDescriptor {
    /// Domain effect metadata (ID, operand shape, channels, structural timing).
    pub spec: EffectSpec,
    /// Engine execution behavior.
    pub execution: EffectExecution,
}

/// Versioned effect execution registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectExecutionRegistry {
    version: u32,
    effects: BTreeMap<EffectId, EffectDescriptor>,
}

impl Default for EffectExecutionRegistry {
    fn default() -> Self {
        Self::with_provisional_builtins()
    }
}

impl EffectExecutionRegistry {
    /// Create an empty registry with an explicit version.
    pub fn new(version: u32) -> Self {
        Self {
            version,
            effects: BTreeMap::new(),
        }
    }

    /// Create the provisional built-in registry matching the domain builtins.
    ///
    /// Production effect IDs, encodings, and driver mappings still require the
    /// documented registry/driver review.
    pub fn with_provisional_builtins() -> Self {
        let mut registry = Self::new(EFFECT_EXECUTION_REGISTRY_VERSION);
        let pitch_channels = BTreeSet::from([Channel::Pulse1, Channel::Pulse2, Channel::Triangle]);
        let volume_channels = BTreeSet::from([Channel::Pulse1, Channel::Pulse2, Channel::Noise]);
        registry.insert(
            EffectSpec::new(
                EffectId("pitch.slide_up".to_owned()),
                "PSU",
                EffectOperandKind::Byte,
                pitch_channels.clone(),
                EffectTiming::Sustained,
                "Pitch slide upward by an unsigned step.",
            ),
            EffectExecution::PitchSlideUp,
        );
        registry.insert(
            EffectSpec::new(
                EffectId("pitch.slide_down".to_owned()),
                "PSD",
                EffectOperandKind::Byte,
                pitch_channels.clone(),
                EffectTiming::Sustained,
                "Pitch slide downward by an unsigned step.",
            ),
            EffectExecution::PitchSlideDown,
        );
        registry.insert(
            EffectSpec::new(
                EffectId("pitch.bend".to_owned()),
                "PBN",
                EffectOperandKind::Signed,
                pitch_channels,
                EffectTiming::Sustained,
                "Signed pitch bend step.",
            ),
            EffectExecution::PitchBend,
        );
        registry.insert(
            EffectSpec::new(
                EffectId("volume.set".to_owned()),
                "VOL",
                EffectOperandKind::Byte,
                volume_channels,
                EffectTiming::Immediate,
                "Set the active driver-level volume.",
            ),
            EffectExecution::SetVolume,
        );
        registry
    }

    /// Registry version stored in compilation identity.
    pub const fn version(&self) -> u32 {
        self.version
    }

    /// Register or replace one effect. Returns the previous entry.
    pub fn insert(
        &mut self,
        spec: EffectSpec,
        execution: EffectExecution,
    ) -> Option<EffectDescriptor> {
        let id = spec.id.clone();
        self.effects
            .insert(id, EffectDescriptor { spec, execution })
    }

    /// Look up one registered effect descriptor.
    pub fn get(&self, id: &EffectId) -> Option<&EffectDescriptor> {
        self.effects.get(id)
    }

    /// Registered descriptors in stable ID order.
    pub fn descriptors(&self) -> impl Iterator<Item = &EffectDescriptor> {
        self.effects.values()
    }

    /// Deterministic content hash of the registry (version + descriptors).
    pub fn content_hash(&self) -> [u8; 32] {
        let mut hasher = Sha256::new();
        hasher.update(b"chipcomposer-effect-execution-registry-v1\n");
        hasher.update(self.version.to_le_bytes());
        hasher.update((self.effects.len() as u64).to_le_bytes());
        for descriptor in self.effects.values() {
            let spec = &descriptor.spec;
            hasher.update((spec.id.0.len() as u64).to_le_bytes());
            hasher.update(spec.id.0.as_bytes());
            hasher.update((spec.mnemonic.len() as u64).to_le_bytes());
            hasher.update(spec.mnemonic.as_bytes());
            hasher.update([operand_kind_tag(spec.operand)]);
            hasher.update((spec.channels.len() as u64).to_le_bytes());
            for channel in &spec.channels {
                hasher.update([channel_index(*channel)]);
            }
            hasher.update([timing_tag(spec.timing)]);
            hasher.update((spec.description.len() as u64).to_le_bytes());
            hasher.update(spec.description.as_bytes());
            hasher.update([execution_tag(descriptor.execution)]);
        }
        hasher.finalize().into()
    }
}

fn operand_kind_tag(kind: EffectOperandKind) -> u8 {
    match kind {
        EffectOperandKind::None => 0,
        EffectOperandKind::Byte => 1,
        EffectOperandKind::Word => 2,
        EffectOperandKind::Pair => 3,
        EffectOperandKind::Signed => 4,
        _ => 0xFF,
    }
}

fn timing_tag(timing: EffectTiming) -> u8 {
    match timing {
        EffectTiming::Immediate => 0,
        EffectTiming::Sustained => 1,
        EffectTiming::OneShot => 2,
        _ => 0xFF,
    }
}

fn execution_tag(execution: EffectExecution) -> u8 {
    match execution {
        EffectExecution::PitchSlideUp => 0,
        EffectExecution::PitchSlideDown => 1,
        EffectExecution::PitchBend => 2,
        EffectExecution::SetVolume => 3,
    }
}

fn channel_index(channel: Channel) -> u8 {
    channel.index() as u8
}

#[cfg(test)]
mod tests {
    use nes_domain::{EffectId, EffectOperandKind, EffectSpec, EffectTiming};
    use nes_hardware::Channel;

    use super::{EFFECT_EXECUTION_REGISTRY_VERSION, EffectExecution, EffectExecutionRegistry};

    #[test]
    fn provisional_registry_is_deterministic_and_versioned() {
        let first = EffectExecutionRegistry::with_provisional_builtins();
        let second = EffectExecutionRegistry::with_provisional_builtins();
        assert_eq!(first.version(), EFFECT_EXECUTION_REGISTRY_VERSION);
        assert_eq!(first, second);
        assert_eq!(first.content_hash(), second.content_hash());
        assert_eq!(first.descriptors().count(), 4);
        assert_eq!(
            first
                .get(&EffectId("pitch.slide_up".to_owned()))
                .map(|descriptor| descriptor.execution),
            Some(EffectExecution::PitchSlideUp)
        );
    }

    #[test]
    fn registry_content_changes_identity_hash() {
        let mut registry = EffectExecutionRegistry::with_provisional_builtins();
        let original = registry.content_hash();
        registry.insert(
            EffectSpec::new(
                EffectId("x.example.effect".to_owned()),
                "X",
                EffectOperandKind::Byte,
                [Channel::Pulse1].into_iter().collect(),
                EffectTiming::Immediate,
                "test effect",
            ),
            EffectExecution::SetVolume,
        );
        assert_ne!(registry.content_hash(), original);
        let mut different_version = EffectExecutionRegistry::new(2);
        for descriptor in registry.descriptors() {
            different_version.insert(descriptor.spec.clone(), descriptor.execution);
        }
        assert_ne!(different_version.content_hash(), registry.content_hash());
    }
}
