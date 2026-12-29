use std::path::Path;
use std::sync::Arc;

use crate::config::{self, AppConfig};
use crate::database::Database;
use crate::error::AppError;
use crate::import_export::{self, ImportReport};
use crate::models::{NewRecord, Record, RecordId, Table, TableId};
use crate::roster::{self, RosterQuery};
use crate::ui;

/// Form state for adding or editing one record. `editing` is `None` when adding.
#[derive(Debug, Clone, Default)]
pub struct RecordForm {
    pub editing: Option<RecordId>,
    pub roll: String,
    pub name: String,
    pub class_name: String,
}

/// Top-level application state. The UI reads and mutates it; business logic lives in other modules.
pub struct PhotoApp {
    pub config: AppConfig,
    /// Last operation result or error, shown in the status bar.
    pub status_message: Option<String>,
    pub db: Database,
    pub tables: Vec<Table>,
    pub selected_table: Option<TableId>,
    /// Records of the selected table. Reloaded after every change.
    pub records: Vec<Record>,
    pub query: RosterQuery,
    pub new_table_name: String,
    pub form: Option<RecordForm>,
    pub pending_delete: Option<RecordId>,
    pub pending_import: Option<ImportReport>,
}

impl PhotoApp {
    pub fn new(cc: &eframe::CreationContext<'_>, config: AppConfig, db: Database) -> Self {
        install_bangla_font(&cc.egui_ctx);
        let mut app = Self {
            config,
            status_message: None,
            db,
            tables: Vec::new(),
            selected_table: None,
            records: Vec::new(),
            query: RosterQuery::default(),
            new_table_name: String::new(),
            form: None,
            pending_delete: None,
            pending_import: None,
        };
        app.reload_tables();
        app
    }

    fn set_error(&mut self, err: AppError) {
        self.status_message = Some(format!("Error: {err}"));
    }

    /// Saves the current settings to the default path and reports the result.
    pub fn save_settings(&mut self) {
        match config::save(&self.config, config::DEFAULT_CONFIG_PATH) {
            Ok(()) => self.status_message = Some("Settings saved".to_owned()),
            Err(e) => self.set_error(e),
        }
    }

    pub fn reload_tables(&mut self) {
        match self.db.list_tables() {
            Ok(tables) => self.tables = tables,
            Err(e) => self.set_error(e),
        }
        // Keep the current selection if it still exists; otherwise select the first table.
        let still_exists = self
            .selected_table
            .is_some_and(|id| self.tables.iter().any(|t| t.id == id));
        if !still_exists {
            self.selected_table = self.tables.first().map(|t| t.id);
        }
        self.reload_records();
    }

    pub fn reload_records(&mut self) {
        let selected = self.selected_table;
        self.records = match selected {
            Some(id) => match self.db.list_records(id) {
                Ok(records) => records,
                Err(e) => {
                    self.set_error(e);
                    Vec::new()
                }
            },
            None => Vec::new(),
        };
    }

    pub fn select_table(&mut self, id: TableId) {
        self.selected_table = Some(id);
        self.form = None;
        self.pending_import = None;
        self.pending_delete = None;
        self.reload_records();
    }

    pub fn create_table(&mut self) {
        let name = match roster::clean_table_name(&self.new_table_name) {
            Ok(name) => name,
            Err(e) => return self.set_error(e),
        };
        match self.db.create_table(&name) {
            Ok(id) => {
                self.new_table_name.clear();
                self.status_message = Some(format!("Table '{name}' created"));
                self.reload_tables();
                self.select_table(id);
            }
            Err(e) => self.set_error(e),
        }
    }

    pub fn begin_add(&mut self) {
        if self.selected_table.is_none() {
            self.status_message = Some("Create or select a table first".to_owned());
            return;
        }
        self.form = Some(RecordForm::default());
    }

    pub fn begin_edit(&mut self, id: RecordId) {
        if let Some(record) = self.records.iter().find(|r| r.id == id) {
            self.form = Some(RecordForm {
                editing: Some(id),
                roll: record.roll.clone(),
                name: record.name.clone(),
                class_name: record.class_name.clone(),
            });
        }
    }

    /// Validates and saves the open form. On error the form stays open so the operator can fix it.
    pub fn save_form(&mut self) {
        let (Some(form), Some(table_id)) = (self.form.clone(), self.selected_table) else {
            return;
        };
        let new = NewRecord {
            roll: form.roll,
            name: form.name,
            class_name: form.class_name,
        };
        let result = roster::clean_record(&new).and_then(|clean| match form.editing {
            Some(id) => self.db.update_record(id, &clean),
            None => self.db.insert_record(table_id, &clean).map(|_| ()),
        });
        match result {
            Ok(()) => {
                self.form = None;
                self.status_message = Some("Record saved".to_owned());
                self.reload_records();
            }
            Err(e) => self.set_error(e),
        }
    }

    pub fn delete_record(&mut self, id: RecordId) {
        match self.db.delete_record(id) {
            Ok(()) => {
                if self.form.as_ref().and_then(|f| f.editing) == Some(id) {
                    self.form = None;
                }
                self.status_message = Some("Record deleted".to_owned());
                self.reload_records();
            }
            Err(e) => self.set_error(e),
        }
    }

    /// Reads a CSV file into a preview. Nothing is saved until the operator confirms.
    pub fn prepare_import(&mut self, path: &Path) {
        if self.selected_table.is_none() {
            self.status_message = Some("Create or select a table before importing".to_owned());
            return;
        }
        match import_export::read_csv_file(path) {
            Ok(report) => {
                self.status_message = Some(format!("{} row(s) ready to import", report.rows.len()));
                self.pending_import = Some(report);
            }
            Err(e) => self.set_error(e),
        }
    }

    pub fn confirm_import(&mut self) {
        let (Some(table_id), Some(report)) = (self.selected_table, self.pending_import.take()) else {
            return;
        };
        match self.db.insert_many(table_id, &report.rows) {
            Ok(count) => {
                self.status_message = Some(format!("{count} record(s) imported"));
                self.reload_records();
            }
            Err(e) => {
                // Keep the preview so the operator can read the problem and try again.
                self.pending_import = Some(report);
                self.set_error(e);
            }
        }
    }

    pub fn cancel_import(&mut self) {
        self.pending_import = None;
    }

    /// Exports the records currently visible after search, filter, and sort.
    pub fn export_visible(&mut self, path: &Path) {
        let visible = roster::apply_query(&self.records, &self.query);
        match import_export::write_csv(path, &visible) {
            Ok(()) => self.status_message = Some(format!("Exported {} record(s)", visible.len())),
            Err(e) => self.set_error(e),
        }
    }
}

impl eframe::App for PhotoApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui::top_bar(ui, self);
        ui::status_bar(ui, self);
        ui::sidebar(ui, self);
        ui::central_panel(ui, self);
    }
}

/// egui's built-in font has no Bangla glyphs, so Bangla names would show as empty boxes.
/// Windows ships Bangla-capable fonts; one is added as a fallback when it is found.
fn install_bangla_font(ctx: &egui::Context) {
    const CANDIDATES: &[&str] = &[r"C:\Windows\Fonts\Nirmala.ttf", r"C:\Windows\Fonts\vrinda.ttf"];

    let Some(bytes) = CANDIDATES.iter().find_map(|path| std::fs::read(*path).ok()) else {
        tracing::warn!("no Bangla font found; Bangla names may not display correctly");
        return;
    };

    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "bangla".to_owned(),
        Arc::new(egui::FontData::from_owned(bytes)),
    );
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        fonts.families.entry(family).or_default().push("bangla".to_owned());
    }
    ctx.set_fonts(fonts);
}
