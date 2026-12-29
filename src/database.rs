use std::path::Path;

use rusqlite::{params, Connection, ErrorCode};

use crate::error::AppError;
use crate::models::{CaptureStatus, NewRecord, Record, RecordId, Table, TableId};

pub const DATABASE_PATH: &str = "data/roster.db";

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS roster_tables (
    id   INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE
);
CREATE TABLE IF NOT EXISTS records (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    table_id    INTEGER NOT NULL REFERENCES roster_tables(id) ON DELETE CASCADE,
    roll        TEXT NOT NULL,
    name        TEXT NOT NULL,
    class_name  TEXT NOT NULL DEFAULT '',
    captured    INTEGER NOT NULL DEFAULT 0,
    photo_path  TEXT,
    UNIQUE (table_id, roll)
);
";

/// SQLite-backed roster storage. Photos are never stored here, only their paths (Phase 5).
pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, AppError> {
        if let Some(parent) = path.as_ref().parent() {
            std::fs::create_dir_all(parent)?;
        }
        Self::init(Connection::open(path)?)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, AppError> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self, AppError> {
        // Enforce foreign keys so deleting a table removes its records.
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        conn.execute_batch(SCHEMA)?;
        Ok(Self { conn })
    }

    pub fn list_tables(&self) -> Result<Vec<Table>, AppError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name FROM roster_tables ORDER BY id")?;
        let rows = stmt.query_map([], |row| {
            Ok(Table {
                id: TableId(row.get(0)?),
                name: row.get(1)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn create_table(&self, name: &str) -> Result<TableId, AppError> {
        self.conn
            .execute("INSERT INTO roster_tables (name) VALUES (?1)", params![name])
            .map_err(|e| map_constraint(e, || format!("a table named '{name}' already exists")))?;
        Ok(TableId(self.conn.last_insert_rowid()))
    }

    pub fn list_records(&self, table_id: TableId) -> Result<Vec<Record>, AppError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, table_id, roll, name, class_name, captured, photo_path
             FROM records WHERE table_id = ?1 ORDER BY id",
        )?;
        let rows = stmt.query_map(params![table_id.0], row_to_record)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn insert_record(&self, table_id: TableId, record: &NewRecord) -> Result<RecordId, AppError> {
        self.conn
            .execute(
                "INSERT INTO records (table_id, roll, name, class_name) VALUES (?1, ?2, ?3, ?4)",
                params![table_id.0, record.roll, record.name, record.class_name],
            )
            .map_err(|e| map_constraint(e, || duplicate_roll_message(&record.roll)))?;
        Ok(RecordId(self.conn.last_insert_rowid()))
    }

    pub fn update_record(&self, id: RecordId, record: &NewRecord) -> Result<(), AppError> {
        let changed = self
            .conn
            .execute(
                "UPDATE records SET roll = ?1, name = ?2, class_name = ?3 WHERE id = ?4",
                params![record.roll, record.name, record.class_name, id.0],
            )
            .map_err(|e| map_constraint(e, || duplicate_roll_message(&record.roll)))?;
        if changed == 0 {
            return Err(AppError::Validation("record no longer exists".into()));
        }
        Ok(())
    }

    pub fn delete_record(&self, id: RecordId) -> Result<(), AppError> {
        let changed = self
            .conn
            .execute("DELETE FROM records WHERE id = ?1", params![id.0])?;
        if changed == 0 {
            return Err(AppError::Validation("record no longer exists".into()));
        }
        Ok(())
    }

    /// Inserts many records in one transaction. If any row fails, nothing is saved.
    pub fn insert_many(&mut self, table_id: TableId, records: &[NewRecord]) -> Result<usize, AppError> {
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO records (table_id, roll, name, class_name) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for record in records {
                stmt.execute(params![table_id.0, record.roll, record.name, record.class_name])
                    .map_err(|e| map_constraint(e, || duplicate_roll_message(&record.roll)))?;
            }
        }
        tx.commit()?;
        Ok(records.len())
    }
}

fn row_to_record(row: &rusqlite::Row<'_>) -> rusqlite::Result<Record> {
    let captured: i64 = row.get(5)?;
    Ok(Record {
        id: RecordId(row.get(0)?),
        table_id: TableId(row.get(1)?),
        roll: row.get(2)?,
        name: row.get(3)?,
        class_name: row.get(4)?,
        status: CaptureStatus::from_flag(captured != 0),
        photo_path: row.get(6)?,
    })
}

/// Turns a SQLite uniqueness failure into a readable validation error. Other errors pass through.
fn map_constraint(err: rusqlite::Error, message: impl FnOnce() -> String) -> AppError {
    match &err {
        rusqlite::Error::SqliteFailure(e, _) if e.code == ErrorCode::ConstraintViolation => {
            AppError::Validation(message())
        }
        _ => AppError::Database(err),
    }
}

fn duplicate_roll_message(roll: &str) -> String {
    format!("roll '{roll}' already exists in this table")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new_record(roll: &str, name: &str) -> NewRecord {
        NewRecord {
            roll: roll.to_owned(),
            name: name.to_owned(),
            class_name: "Class 1".to_owned(),
        }
    }

    #[test]
    fn table_names_are_unique_case_insensitively() {
        let db = Database::open_in_memory().unwrap();
        db.create_table("Class 1").unwrap();
        let err = db.create_table("class 1").unwrap_err();
        assert!(matches!(err, AppError::Validation(_)));
    }

    #[test]
    fn insert_list_update_delete_record() {
        let db = Database::open_in_memory().unwrap();
        let table = db.create_table("Class 1").unwrap();

        let id = db.insert_record(table, &new_record("5", "Rahim")).unwrap();
        let rows = db.list_records(table).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].name, "Rahim");
        assert_eq!(rows[0].status, CaptureStatus::Pending);

        db.update_record(id, &new_record("5", "Rahim Ahmed")).unwrap();
        assert_eq!(db.list_records(table).unwrap()[0].name, "Rahim Ahmed");

        db.delete_record(id).unwrap();
        assert!(db.list_records(table).unwrap().is_empty());
    }

    #[test]
    fn duplicate_roll_in_same_table_is_rejected() {
        let db = Database::open_in_memory().unwrap();
        let table = db.create_table("Class 1").unwrap();
        db.insert_record(table, &new_record("5", "Rahim")).unwrap();
        let err = db.insert_record(table, &new_record("5", "Karim")).unwrap_err();
        assert!(matches!(err, AppError::Validation(_)));
    }

    #[test]
    fn same_roll_is_allowed_in_different_tables() {
        let db = Database::open_in_memory().unwrap();
        let t1 = db.create_table("Class 1").unwrap();
        let t2 = db.create_table("Class 2").unwrap();
        db.insert_record(t1, &new_record("5", "Rahim")).unwrap();
        db.insert_record(t2, &new_record("5", "Karim")).unwrap();
    }

    #[test]
    fn failed_batch_import_saves_nothing() {
        let mut db = Database::open_in_memory().unwrap();
        let table = db.create_table("Class 1").unwrap();
        let batch = vec![new_record("1", "Rahim"), new_record("1", "Karim")];
        assert!(db.insert_many(table, &batch).is_err());
        assert!(db.list_records(table).unwrap().is_empty());
    }
}
