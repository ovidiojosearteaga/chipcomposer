//! Native executable entry point for the internal ChipComposer Beta editor.

use chipcomposer_gui::app::{AppState, render_app};
use chipcomposer_gui::workspace::default_layout_path;

struct BetaApp {
    state: AppState,
}

impl eframe::App for BetaApp {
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
