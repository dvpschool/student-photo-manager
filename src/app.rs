use crate::config::{self, AppConfig};
use crate::ui;

/// Top-level application state. The UI reads and mutates it; business logic lives in other modules.
pub struct PhotoApp {
    pub config: AppConfig,
    /// Last operation result shown in the status bar.
    pub status_message: Option<String>,
}

impl PhotoApp {
    pub fn new(_cc: &eframe::CreationContext<'_>, config: AppConfig) -> Self {
        Self {
            config,
            status_message: None,
        }
    }

    /// Saves the current settings to the default path and reports the result in the status bar.
    pub fn save_settings(&mut self) {
        let result = config::save(&self.config, config::DEFAULT_CONFIG_PATH);
        self.status_message = Some(match result {
            Ok(()) => "Settings saved".to_owned(),
            Err(e) => format!("Could not save settings: {e}"),
        });
    }
}

impl eframe::App for PhotoApp {
    /// egui 0.38: the root UI is drawn in `ui`, and panels are placed inside it.
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui::top_bar(ui, self);
        ui::status_bar(ui, self);
        ui::central_panel(ui, self);
    }
}
