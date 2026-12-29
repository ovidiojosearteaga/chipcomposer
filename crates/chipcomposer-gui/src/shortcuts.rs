//! Central keyboard shortcut registry for global/application commands.
//!
//! Tracker-local editing keys (cell navigation, entry, clipboard, effect
//! column) remain routed by `TrackerState` when a tracker cell owns focus.
//! This registry provides one deterministic mapping for application modes,
//! file/project actions, transport, and utility panels, and exposes display
//! labels for menus/settings/help.

use eframe::egui::{Key, Modifiers};

/// Application-level shortcut action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShortcutAction {
    /// Switch to Compose mode.
    ModeCompose,
    /// Switch to Instruments mode.
    ModeInstruments,
    /// Switch to Samples mode.
    ModeSamples,
    /// Switch to Arrange mode.
    ModeArrange,
    /// Switch to Export mode.
    ModeExport,
    /// Request New Project.
    NewProject,
    /// Focus the Open package path field.
    FocusOpenPath,
    /// Request Save with the current package path.
    SaveProject,
    /// Undo the last domain transaction.
    Undo,
    /// Redo the last undone transaction.
    Redo,
    /// Copy tracker rows.
    Copy,
    /// Cut tracker rows.
    Cut,
    /// Paste tracker rows.
    Paste,
    /// Compile the selected song.
    Compile,
    /// Play or pause transport.
    PlayPause,
    /// Stop transport.
    Stop,
    /// Panic silence.
    PanicSilence,
    /// Toggle loop playback.
    ToggleLoop,
    /// Focus the tracker grid/cell.
    FocusTracker,
    /// Open the command palette.
    CommandPalette,
    /// Toggle the transport/monitor scope dialog.
    ToggleMonitor,
    /// Toggle the job center.
    ToggleJobCenter,
    /// Toggle the settings dialog.
    ToggleSettings,
    /// Save workspace layout.
    SaveLayout,
    /// Reset workspace layout.
    ResetLayout,
}

/// One shortcut binding/display entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutBinding {
    /// Bound action.
    pub action: ShortcutAction,
    /// Logical key.
    pub key: Key,
    /// Required modifier state; ctrl/command are matched equivalently.
    pub modifiers: Modifiers,
    /// Human-readable label.
    pub label: &'static str,
}

/// Deterministic shortcut matcher.
#[derive(Debug, Clone)]
pub struct ShortcutRouter {
    bindings: Vec<ShortcutBinding>,
}

impl Default for ShortcutRouter {
    fn default() -> Self {
        Self::new()
    }
}

impl ShortcutRouter {
    /// Build the default registry.
    pub fn new() -> Self {
        let command = |shift: bool| Modifiers {
            ctrl: true,
            command: true,
            shift,
            ..Modifiers::NONE
        };
        let bindings = vec![
            ShortcutBinding {
                action: ShortcutAction::ModeCompose,
                key: Key::Num1,
                modifiers: command(false),
                label: "Compose mode",
            },
            ShortcutBinding {
                action: ShortcutAction::ModeInstruments,
                key: Key::Num2,
                modifiers: command(false),
                label: "Instruments mode",
            },
            ShortcutBinding {
                action: ShortcutAction::ModeSamples,
                key: Key::Num3,
                modifiers: command(false),
                label: "Samples mode",
            },
            ShortcutBinding {
                action: ShortcutAction::ModeArrange,
                key: Key::Num4,
                modifiers: command(false),
                label: "Arrange mode",
            },
            ShortcutBinding {
                action: ShortcutAction::ModeExport,
                key: Key::Num5,
                modifiers: command(false),
                label: "Export mode",
            },
            ShortcutBinding {
                action: ShortcutAction::NewProject,
                key: Key::N,
                modifiers: command(false),
                label: "New Project",
            },
            ShortcutBinding {
                action: ShortcutAction::FocusOpenPath,
                key: Key::O,
                modifiers: command(false),
                label: "Focus Open path",
            },
            ShortcutBinding {
                action: ShortcutAction::SaveProject,
                key: Key::S,
                modifiers: command(false),
                label: "Save project",
            },
            ShortcutBinding {
                action: ShortcutAction::Undo,
                key: Key::Z,
                modifiers: command(false),
                label: "Undo",
            },
            ShortcutBinding {
                action: ShortcutAction::Redo,
                key: Key::Z,
                modifiers: command(true),
                label: "Redo",
            },
            ShortcutBinding {
                action: ShortcutAction::Redo,
                key: Key::Y,
                modifiers: command(false),
                label: "Redo",
            },
            ShortcutBinding {
                action: ShortcutAction::Copy,
                key: Key::C,
                modifiers: command(false),
                label: "Copy rows",
            },
            ShortcutBinding {
                action: ShortcutAction::Cut,
                key: Key::X,
                modifiers: command(false),
                label: "Cut rows",
            },
            ShortcutBinding {
                action: ShortcutAction::Paste,
                key: Key::V,
                modifiers: command(false),
                label: "Paste rows",
            },
            ShortcutBinding {
                action: ShortcutAction::Compile,
                key: Key::F5,
                modifiers: Modifiers::NONE,
                label: "Compile",
            },
            ShortcutBinding {
                action: ShortcutAction::PlayPause,
                key: Key::Space,
                modifiers: Modifiers::NONE,
                label: "Play/Pause",
            },
            ShortcutBinding {
                action: ShortcutAction::Stop,
                key: Key::Space,
                modifiers: command(false),
                label: "Stop",
            },
            ShortcutBinding {
                action: ShortcutAction::PanicSilence,
                key: Key::Period,
                modifiers: command(false),
                label: "Panic silence",
            },
            ShortcutBinding {
                action: ShortcutAction::ToggleLoop,
                key: Key::L,
                modifiers: command(false),
                label: "Toggle loop",
            },
            ShortcutBinding {
                action: ShortcutAction::FocusTracker,
                key: Key::T,
                modifiers: command(true),
                label: "Focus tracker",
            },
            ShortcutBinding {
                action: ShortcutAction::CommandPalette,
                key: Key::P,
                modifiers: command(true),
                label: "Command palette",
            },
            ShortcutBinding {
                action: ShortcutAction::ToggleMonitor,
                key: Key::M,
                modifiers: command(true),
                label: "Transport monitor",
            },
            ShortcutBinding {
                action: ShortcutAction::ToggleJobCenter,
                key: Key::J,
                modifiers: command(true),
                label: "Job center",
            },
            ShortcutBinding {
                action: ShortcutAction::ToggleSettings,
                key: Key::Comma,
                modifiers: command(false),
                label: "Settings",
            },
            ShortcutBinding {
                action: ShortcutAction::SaveLayout,
                key: Key::S,
                modifiers: Modifiers {
                    ctrl: true,
                    command: true,
                    alt: true,
                    ..Modifiers::NONE
                },
                label: "Save workspace layout",
            },
            ShortcutBinding {
                action: ShortcutAction::ResetLayout,
                key: Key::R,
                modifiers: Modifiers {
                    ctrl: true,
                    command: true,
                    alt: true,
                    ..Modifiers::NONE
                },
                label: "Reset workspace layout",
            },
        ];
        Self { bindings }
    }

    /// All bindings in deterministic order.
    pub fn bindings(&self) -> &[ShortcutBinding] {
        &self.bindings
    }

    /// Resolve a key press to an action.
    pub fn action_for(&self, key: Key, modifiers: Modifiers) -> Option<ShortcutAction> {
        let ctrl = modifiers.ctrl || modifiers.command;
        self.bindings.iter().find_map(|binding| {
            let binding_ctrl = binding.modifiers.ctrl || binding.modifiers.command;
            (binding.key == key
                && binding_ctrl == ctrl
                && binding.modifiers.shift == modifiers.shift
                && binding.modifiers.alt == modifiers.alt)
                .then_some(binding.action)
        })
    }

    /// Display label for an action's primary binding.
    pub fn binding_label(&self, action: ShortcutAction) -> String {
        let Some(binding) = self.bindings.iter().find(|b| b.action == action) else {
            return String::new();
        };
        let mut parts = Vec::new();
        if binding.modifiers.ctrl || binding.modifiers.command {
            parts.push("Ctrl".to_owned());
        }
        if binding.modifiers.alt {
            parts.push("Alt".to_owned());
        }
        if binding.modifiers.shift {
            parts.push("Shift".to_owned());
        }
        parts.push(format!("{:?}", binding.key));
        parts.join("+")
    }
}
