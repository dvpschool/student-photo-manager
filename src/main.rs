// Hide the console window in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod camera;
mod config;
mod database;
mod error;
mod import_export;
mod models;
mod roster;
mod ui;

use anyhow::{anyhow, Result};

fn main() -> Result<()> {
    tracing_subscriber::fmt().init();

    let config = config::load_or_default(config::DEFAULT_CONFIG_PATH)?;
    let db = database::Database::open(database::DATABASE_PATH)?;
    tracing::info!("settings and roster database loaded");

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Student Photo Manager")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([980.0, 600.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Student Photo Manager",
        options,
        Box::new(move |cc| Ok(Box::new(app::PhotoApp::new(cc, config, db)))),
    )
    .map_err(|e| anyhow!("GUI failed to start: {e}"))
}
