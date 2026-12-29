//! Native executable entry point for the internal ChipComposer Beta editor.

use chipcomposer_gui::app::{AppState, render_app};
use chipcomposer_gui::workspace::default_layout_path;

struct BetaApp {
    state: AppState,
}

impl eframe::App for BetaApp {
    fn logic(&mut self, ctx: &eframe::egui::Context, _frame: &mut eframe::Frame) {
        // eframe skips `ui` while the root window is hidden/minimized; still
        // process native focus loss so held keys/entry/drag cannot remain stuck.
        if ctx.input(|input| input.viewport().focused) == Some(false) {
            self.state.observe_native_window_focus(false);
        }
        // Retry bounded PreviewStop delivery even when eframe skips `ui` while
        // the window is minimized/unfocused; keep repainting until accepted.
        if self.state.panels.playback.has_pending_preview_stops() {
            self.state.panels.playback.poll();
            if self.state.panels.playback.has_pending_preview_stops() {
                ctx.request_repaint();
            }
        }
    }

    fn ui(&mut self, ui: &mut eframe::egui::Ui, _frame: &mut eframe::Frame) {
        render_app(ui, &mut self.state);
    }
}

fn main() -> eframe::Result {
    let mut state = AppState::new();
    state.load_or_default_layout(default_layout_path());
    state.configure_default_autosave();
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("ChipComposer Beta (internal prototype)")
            .with_inner_size([1280.0, 800.0]),
        ..Default::default()
    };
    eframe::run_native(
        "ChipComposer Beta",
        options,
        Box::new(move |_creation_context| Ok(Box::new(BetaApp { state }))),
    )
}
