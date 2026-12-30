use crate::app::{CameraStatus, PhotoApp};
use crate::models::{RecordId, TableId};
use crate::roster::{self, SortKey, StatusFilter};

/// Action chosen on a roster row. Collected while drawing, applied afterwards to avoid borrow conflicts.
enum RowAction {
    Edit(RecordId),
    Delete(RecordId),
}

/// Top navigation: app name, camera status placeholder, and output folder setting.
pub fn top_bar(ui: &mut egui::Ui, app: &mut PhotoApp) {
    egui::Panel::top("top_bar").show(ui, |ui| {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.heading("Student Photo Manager");
            ui.separator();
            ui.label(app.camera_status_text());
            ui.separator();
            ui.label("Output folder:");
            ui.add(egui::TextEdit::singleline(&mut app.config.output_dir).desired_width(260.0));
            if ui.button("Save settings").clicked() {
                app.save_settings();
            }
        });
        ui.add_space(4.0);
    });
}

/// Bottom status bar: record counts for the selected table and the last operation message.
pub fn status_bar(ui: &mut egui::Ui, app: &PhotoApp) {
    let counts = roster::counts(&app.records);
    egui::Panel::bottom("status_bar").show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(format!("Total: {}", counts.total));
            ui.separator();
            ui.label(format!("Captured: {}", counts.captured));
            ui.separator();
            ui.label(format!("Pending: {}", counts.pending));
            ui.separator();
            ui.label(format!("Output: {}", app.config.output_dir));
            if let Some(message) = &app.status_message {
                ui.separator();
                ui.label(message);
            }
        });
    });
}

/// Left sidebar: table list, new table, and CSV import/export.
pub fn sidebar(ui: &mut egui::Ui, app: &mut PhotoApp) {
    egui::Panel::left("sidebar")
        .resizable(false)
        .default_size(230.0)
        .show(ui, |ui| {
            ui.heading("Tables");
            ui.separator();

            let mut clicked: Option<TableId> = None;
            for table in &app.tables {
                let selected = app.selected_table == Some(table.id);
                if ui.selectable_label(selected, table.name.as_str()).clicked() {
                    clicked = Some(table.id);
                }
            }
            if let Some(id) = clicked {
                app.select_table(id);
            }
            if app.tables.is_empty() {
                ui.label("No tables yet. Create one below.");
            }

            ui.separator();
            ui.label("New table name:");
            ui.text_edit_singleline(&mut app.new_table_name);
            if ui.button("Add table").clicked() {
                app.create_table();
            }

            ui.separator();
            if ui.button("Import CSV").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("CSV", &["csv"])
                    .pick_file()
                {
                    app.prepare_import(&path);
                }
            }
            let can_export = app.selected_table.is_some();
            if ui
                .add_enabled(can_export, egui::Button::new("Export CSV"))
                .clicked()
            {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("roster.csv")
                    .add_filter("CSV", &["csv"])
                    .save_file()
                {
                    app.export_visible(&path);
                }
            }
        });
}

/// Main workspace: toolbar, optional import preview and record form, then the roster table.
pub fn central_panel(ui: &mut egui::Ui, app: &mut PhotoApp) {
    egui::CentralPanel::default().show(ui, |ui| {
        if app.selected_table.is_none() {
            ui.vertical_centered(|ui| {
                ui.add_space(80.0);
                ui.heading("Create or select a table to begin");
                ui.label("Use the 'New table name' box on the left.");
            });
            return;
        }

        toolbar(ui, app);
        ui.separator();

        if app.pending_import.is_some() {
            import_preview(ui, app);
            ui.separator();
        }
        if app.form.is_some() {
            record_form(ui, app);
            ui.separator();
        }
        roster_grid(ui, app);
    });

    confirm_delete(ui.ctx(), app);
}

/// Right panel: camera selection, start/stop, live preview, and still capture.
pub fn camera_panel(ui: &mut egui::Ui, app: &mut PhotoApp) {
    enum CameraAction {
        Refresh,
        Start,
        Stop,
        Capture,
    }
    let mut action: Option<CameraAction> = None;

    egui::Panel::right("camera_panel")
        .resizable(false)
        .default_size(340.0)
        .show(ui, |ui| {
            ui.heading("Camera");
            ui.separator();

            let current_name = app
                .selected_camera
                .and_then(|i| app.cameras.get(i))
                .map(|c| c.name.clone())
                .unwrap_or_else(|| "No camera found".to_owned());
            let mut chosen = app.selected_camera;
            ui.label("Device:");
            egui::ComboBox::from_id_salt("camera_select")
                .selected_text(current_name)
                .show_ui(ui, |ui| {
                    for (i, cam) in app.cameras.iter().enumerate() {
                        ui.selectable_value(&mut chosen, Some(i), cam.name.as_str());
                    }
                });
            app.selected_camera = chosen;

            let is_live = matches!(app.camera_status, CameraStatus::Live { .. });
            let is_running = is_live || matches!(app.camera_status, CameraStatus::Starting(_));

            ui.horizontal(|ui| {
                if ui.button("Refresh").clicked() {
                    action = Some(CameraAction::Refresh);
                }
                if ui
                    .add_enabled(!is_running && app.selected_camera.is_some(), egui::Button::new("Start"))
                    .clicked()
                {
                    action = Some(CameraAction::Start);
                }
                if ui.add_enabled(is_running, egui::Button::new("Stop")).clicked() {
                    action = Some(CameraAction::Stop);
                }
            });

            ui.separator();
            ui.label(app.camera_status_text());
            if let CameraStatus::Error(message) = &app.camera_status {
                ui.colored_label(egui::Color32::RED, message.as_str());
            }

            if let Some(texture) = &app.preview {
                let [w, h] = texture.size();
                let width = ui.available_width().min(320.0);
                let height = width * h as f32 / w.max(1) as f32;
                ui.add(egui::Image::from_texture(texture).fit_to_exact_size(egui::vec2(width, height)));
            } else {
                ui.add_space(20.0);
                ui.label("No preview. Connect Camo on the phone, then press Start.");
            }

            ui.separator();
            if ui
                .add_enabled(is_live, egui::Button::new("Capture still"))
                .clicked()
            {
                action = Some(CameraAction::Capture);
            }
            if let Some(frame) = &app.last_capture {
                ui.label(format!("Last capture: {}x{}", frame.width, frame.height));
            }
        });

    match action {
        Some(CameraAction::Refresh) => app.refresh_cameras(),
        Some(CameraAction::Start) => app.start_camera(),
        Some(CameraAction::Stop) => app.stop_camera(),
        Some(CameraAction::Capture) => app.capture_still(),
        None => {}
    }
}

fn toolbar(ui: &mut egui::Ui, app: &mut PhotoApp) {
    ui.horizontal(|ui| {
        ui.label("Search:");
        ui.add(egui::TextEdit::singleline(&mut app.query.search).desired_width(180.0));
        ui.separator();
        ui.selectable_value(&mut app.query.status, StatusFilter::All, "All");
        ui.selectable_value(&mut app.query.status, StatusFilter::Pending, "Pending");
        ui.selectable_value(&mut app.query.status, StatusFilter::Captured, "Captured");
        ui.separator();
        egui::ComboBox::from_id_salt("sort_order")
            .selected_text(sort_label(app.query.sort))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut app.query.sort, SortKey::Roll, "Sort by roll");
                ui.selectable_value(&mut app.query.sort, SortKey::Name, "Sort by name");
            });
        ui.separator();
        if ui.button("Add record").clicked() {
            app.begin_add();
        }
    });
}

fn sort_label(sort: SortKey) -> &'static str {
    match sort {
        SortKey::Roll => "Sort by roll",
        SortKey::Name => "Sort by name",
    }
}

fn import_preview(ui: &mut egui::Ui, app: &mut PhotoApp) {
    let mut confirm = false;
    let mut cancel = false;

    if let Some(report) = &app.pending_import {
        ui.heading("Import preview");
        ui.label(format!(
            "Ready: {}   Errors: {}   Duplicates skipped: {}",
            report.rows.len(),
            report.issues.len(),
            report.duplicates.len()
        ));
        egui::ScrollArea::vertical()
            .max_height(140.0)
            .show(ui, |ui| {
                for issue in &report.issues {
                    ui.colored_label(
                        egui::Color32::RED,
                        format!("Line {}: {}", issue.line, issue.message),
                    );
                }
                for roll in &report.duplicates {
                    ui.label(format!("Duplicate roll skipped: {roll}"));
                }
            });
        ui.horizontal(|ui| {
            let label = format!("Import {} record(s)", report.rows.len());
            if ui
                .add_enabled(!report.rows.is_empty(), egui::Button::new(label))
                .clicked()
            {
                confirm = true;
            }
            if ui.button("Cancel import").clicked() {
                cancel = true;
            }
        });
    }

    if confirm {
        app.confirm_import();
    }
    if cancel {
        app.cancel_import();
    }
}

fn record_form(ui: &mut egui::Ui, app: &mut PhotoApp) {
    let mut save = false;
    let mut cancel = false;

    if let Some(form) = app.form.as_mut() {
        ui.heading(if form.editing.is_some() {
            "Edit record"
        } else {
            "Add record"
        });
        ui.horizontal(|ui| {
            ui.label("Roll");
            ui.add(egui::TextEdit::singleline(&mut form.roll).desired_width(80.0));
            ui.label("Name");
            ui.add(egui::TextEdit::singleline(&mut form.name).desired_width(240.0));
            ui.label("Class");
            ui.add(egui::TextEdit::singleline(&mut form.class_name).desired_width(140.0));
        });
        ui.horizontal(|ui| {
            if ui.button("Save").clicked() {
                save = true;
            }
            if ui.button("Cancel").clicked() {
                cancel = true;
            }
        });
    }

    if save {
        app.save_form();
    }
    if cancel {
        app.form = None;
    }
}

fn roster_grid(ui: &mut egui::Ui, app: &mut PhotoApp) {
    let visible = roster::apply_query(&app.records, &app.query);
    ui.label(format!(
        "Showing {} of {} record(s)",
        visible.len(),
        app.records.len()
    ));

    if app.records.is_empty() {
        ui.label("No records in this table yet. Add one or import a CSV file.");
        return;
    }

    let mut action: Option<RowAction> = None;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Grid::new("roster_grid")
                .striped(true)
                .spacing([14.0, 6.0])
                .show(ui, |ui| {
                    ui.strong("Roll");
                    ui.strong("Name");
                    ui.strong("Class");
                    ui.strong("Status");
                    ui.strong("");
                    ui.strong("");
                    ui.end_row();

                    for record in &visible {
                        ui.label(record.roll.as_str());
                        ui.label(record.name.as_str());
                        ui.label(record.class_name.as_str());
                        ui.label(record.status.label());
                        if ui.button("Edit").clicked() {
                            action = Some(RowAction::Edit(record.id));
                        }
                        if ui.button("Delete").clicked() {
                            action = Some(RowAction::Delete(record.id));
                        }
                        ui.end_row();
                    }
                });
        });

    match action {
        Some(RowAction::Edit(id)) => app.begin_edit(id),
        Some(RowAction::Delete(id)) => app.pending_delete = Some(id),
        None => {}
    }
}

fn confirm_delete(ctx: &egui::Context, app: &mut PhotoApp) {
    let Some(id) = app.pending_delete else {
        return;
    };
    let name = app
        .records
        .iter()
        .find(|r| r.id == id)
        .map(|r| r.name.clone())
        .unwrap_or_default();

    let mut decision: Option<bool> = None;
    egui::Window::new("Delete record?")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.label(format!("Delete '{name}'? This cannot be undone."));
            ui.horizontal(|ui| {
                if ui.button("Delete").clicked() {
                    decision = Some(true);
                }
                if ui.button("Cancel").clicked() {
                    decision = Some(false);
                }
            });
        });

    match decision {
        Some(true) => {
            app.pending_delete = None;
            app.delete_record(id);
        }
        Some(false) => app.pending_delete = None,
        None => {}
    }
}
