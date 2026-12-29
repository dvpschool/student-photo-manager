use crate::app::PhotoApp;

/// Top navigation: app name, camera status placeholder, and output folder setting.
pub fn top_bar(ctx: &egui::Context, app: &mut PhotoApp) {
    egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.heading("Student Photo Manager");
            ui.separator();
            // Real camera status is wired in Phase 4.
            ui.label("Camera: not connected");
            ui.separator();
            ui.label("Output folder:");
            ui.add(egui::TextEdit::singleline(&mut app.config.output_dir).desired_width(320.0));
            if ui.button("Save settings").clicked() {
                app.save_settings();
            }
        });
        ui.add_space(4.0);
    });
}

/// Bottom status bar: record counts (zero until Phase 3) and the last operation message.
pub fn status_bar(ctx: &egui::Context, app: &PhotoApp) {
    egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.label("Total: 0");
            ui.separator();
            ui.label("Captured: 0");
            ui.separator();
            ui.label("Pending: 0");
            ui.separator();
            ui.label(format!("Output: {}", app.config.output_dir));
            if let Some(message) = &app.status_message {
                ui.separator();
                ui.label(message);
            }
        });
    });
}

/// Main workspace. Phase 2 only shows a welcome message; roster and camera panels come later.
pub fn central_panel(ctx: &egui::Context, _app: &mut PhotoApp) {
    egui::CentralPanel::default().show(ctx, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(80.0);
            ui.heading("Foundation ready");
            ui.label("Roster, camera, and capture features will be added in the next phases.");
        });
    });
}
