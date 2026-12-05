//! Sequential project-format migration plumbing.
//!
//! The native project format is currently at version 2. Version 1 is the first
//! implemented project schema, and the built-in v1→v2 step materializes the
//! canonical nullable `preset_metadata` field. This module establishes the
//! deterministic pipeline that future versions must extend; every migration
//! requires a golden before/after fixture per `docs/08-project-format.md`.
//!
//! A migration operates on the decoded JSON value, not on the current Rust
//! structs. That is what allows an old schema to be parsed without silently
//! dropping fields that the current schema does not understand.

use serde_json::Value;

/// Oldest format version understood by this reader.
pub const CURRENT_FORMAT_VERSION: u32 = 2;

/// Record of a successful migration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationReport {
    /// Source format version.
    pub from_version: u32,
    /// Destination format version.
    pub to_version: u32,
}

/// A migration failure.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum MigrationError {
    /// No step is registered for the next required version.
    #[error("no project migration is registered from format version {from_version}")]
    MissingStep {
        /// Version that could not be migrated.
        from_version: u32,
    },
    /// The requested chain moves backwards or is otherwise invalid.
    #[error("invalid migration chain from version {from_version} to {to_version}")]
    InvalidChain {
        /// Requested source version.
        from_version: u32,
        /// Requested destination version.
        to_version: u32,
    },
    /// A migration step rejected the source document.
    #[error("project migration from version {from_version} to {to_version} failed: {message}")]
    StepFailed {
        /// Source version of the failing step.
        from_version: u32,
        /// Destination version of the failing step.
        to_version: u32,
        /// Step-provided failure detail.
        message: String,
    },
}

/// One pure, single-version migration step.
#[derive(Debug, Clone, Copy)]
pub(crate) struct MigrationStep {
    /// Source version.
    pub from_version: u32,
    /// Destination version; must be exactly `from_version + 1`.
    pub to_version: u32,
    /// Pure JSON-to-JSON migration.
    pub apply: fn(Value) -> Result<Value, String>,
}

/// Return the built-in migration chain.
///
/// Format version 1 is the only historical schema. Version 2 adds optional
/// instrument preset provenance metadata; the step materializes the explicit
/// `null` default so the migration is deterministic before the current structs
/// parse the document.
pub(crate) fn builtin_steps() -> &'static [MigrationStep] {
    static STEPS: [MigrationStep; 1] = [MigrationStep {
        from_version: 1,
        to_version: 2,
        apply: migrate_v1_to_v2,
    }];
    &STEPS
}

fn migrate_v1_to_v2(mut value: Value) -> Result<Value, String> {
    let instruments = value
        .get_mut("instruments")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| "version 1 document has no instruments array".to_owned())?;
    for instrument in instruments {
        let object = instrument
            .as_object_mut()
            .ok_or_else(|| "version 1 instrument is not an object".to_owned())?;
        object
            .entry("preset_metadata".to_owned())
            .or_insert(Value::Null);
    }
    Ok(value)
}

/// Apply the built-in migration chain to a decoded project document.
pub(crate) fn migrate_value(
    value: Value,
    from_version: u32,
    to_version: u32,
) -> Result<(Value, Option<MigrationReport>), MigrationError> {
    apply_migration_steps(value, from_version, to_version, builtin_steps())
}

/// Apply an explicit chain of steps. Kept crate-private so tests can prove the
/// sequential and failure semantics without pretending a historical schema
/// exists in production.
pub(crate) fn apply_migration_steps(
    mut value: Value,
    from_version: u32,
    to_version: u32,
    steps: &[MigrationStep],
) -> Result<(Value, Option<MigrationReport>), MigrationError> {
    if from_version > to_version {
        return Err(MigrationError::InvalidChain {
            from_version,
            to_version,
        });
    }
    if from_version == to_version {
        return Ok((value, None));
    }

    let mut version = from_version;
    while version < to_version {
        let step = steps
            .iter()
            .find(|step| step.from_version == version)
            .ok_or(MigrationError::MissingStep {
                from_version: version,
            })?;
        if step.to_version != version.saturating_add(1) {
            return Err(MigrationError::InvalidChain {
                from_version: version,
                to_version: step.to_version,
            });
        }
        value = (step.apply)(value).map_err(|message| MigrationError::StepFailed {
            from_version: step.from_version,
            to_version: step.to_version,
            message,
        })?;
        version = step.to_version;
    }

    Ok((
        value,
        Some(MigrationReport {
            from_version,
            to_version,
        }),
    ))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{
        MigrationError, MigrationStep, apply_migration_steps, builtin_steps, migrate_value,
    };

    fn add_one(value: serde_json::Value) -> Result<serde_json::Value, String> {
        let mut value = value;
        let current = value
            .get("version")
            .and_then(serde_json::Value::as_u64)
            .ok_or_else(|| "missing version".to_owned())?;
        value["version"] = json!(current + 1);
        Ok(value)
    }

    fn fail(_value: serde_json::Value) -> Result<serde_json::Value, String> {
        Err("intentional failure".to_owned())
    }

    #[test]
    fn builtin_chain_accepts_current_version_without_a_report() {
        let (value, report) = migrate_value(json!({ "version": 2 }), 2, 2).unwrap();
        assert_eq!(value, json!({ "version": 2 }));
        assert!(report.is_none());
        assert_eq!(builtin_steps().len(), 1);
    }

    #[test]
    fn version_one_documents_gain_explicit_preset_metadata_default() {
        let (value, report) = migrate_value(
            json!({
                "instruments": [
                    { "id": 10 },
                    { "id": 11, "preset_metadata": { "author": "a" } }
                ]
            }),
            1,
            2,
        )
        .unwrap();
        assert_eq!(value["instruments"][0]["preset_metadata"], Value::Null);
        assert_eq!(
            value["instruments"][1]["preset_metadata"]["author"],
            json!("a")
        );
        assert_eq!(
            report,
            Some(super::MigrationReport {
                from_version: 1,
                to_version: 2
            })
        );
    }

    #[test]
    fn malformed_version_one_document_is_rejected() {
        match migrate_value(json!({}), 1, 2) {
            Ok(_) => panic!("expected a migration failure"),
            Err(MigrationError::StepFailed {
                from_version,
                to_version,
                ..
            }) => {
                assert_eq!(from_version, 1);
                assert_eq!(to_version, 2);
            }
            Err(other) => panic!("unexpected migration error: {other:?}"),
        }
    }

    #[test]
    fn sequential_steps_are_applied_in_order() {
        let steps = [
            MigrationStep {
                from_version: 1,
                to_version: 2,
                apply: add_one,
            },
            MigrationStep {
                from_version: 2,
                to_version: 3,
                apply: add_one,
            },
        ];
        let (value, report) = apply_migration_steps(json!({ "version": 1 }), 1, 3, &steps).unwrap();
        assert_eq!(value, json!({ "version": 3 }));
        assert_eq!(
            report,
            Some(super::MigrationReport {
                from_version: 1,
                to_version: 3
            })
        );
    }

    #[test]
    fn missing_step_is_reported_before_mutation() {
        let steps = [MigrationStep {
            from_version: 1,
            to_version: 2,
            apply: add_one,
        }];
        match apply_migration_steps(json!({ "version": 1 }), 1, 3, &steps) {
            Ok(_) => panic!("expected a missing step"),
            Err(MigrationError::MissingStep { from_version }) => assert_eq!(from_version, 2),
            Err(other) => panic!("unexpected migration error: {other:?}"),
        }
    }

    #[test]
    fn failing_step_reports_source_and_destination() {
        let steps = [MigrationStep {
            from_version: 1,
            to_version: 2,
            apply: fail,
        }];
        match apply_migration_steps(json!({ "version": 1 }), 1, 2, &steps) {
            Ok(_) => panic!("expected a failing step"),
            Err(MigrationError::StepFailed {
                from_version,
                to_version,
                message,
            }) => {
                assert_eq!(from_version, 1);
                assert_eq!(to_version, 2);
                assert_eq!(message, "intentional failure");
            }
            Err(other) => panic!("unexpected migration error: {other:?}"),
        }
    }

    #[test]
    fn backwards_chain_is_rejected() {
        match apply_migration_steps(json!({}), 3, 2, &[]) {
            Ok(_) => panic!("expected an invalid chain"),
            Err(MigrationError::InvalidChain {
                from_version,
                to_version,
            }) => {
                assert_eq!(from_version, 3);
                assert_eq!(to_version, 2);
            }
            Err(other) => panic!("unexpected migration error: {other:?}"),
        }
    }
}
