// Hide the console window in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod error;
mod models;
mod ui;

use anyhow::{anyhow, Result};

fn main() -> Result<()> {
    tracing_subscriber::fmt().init();

    let config = config::load_or_default(config::DEFAULT_CONFIG_PATH)?;
    tracing::info!("configuration loaded");

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Student Photo Manager")
            .with_inner_size([1200.0, 760.0])
            .with_min_inner_size([900.0, 560.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Student Photo Manager",
        options,
        Box::new(move |cc| Ok(Box::new(app::PhotoApp::new(cc, config)))),
    )
    .map_err(|e| anyhow!("GUI failed to start: {e}"))
}
