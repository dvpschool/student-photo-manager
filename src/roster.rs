//! Pure roster logic: validation, search, filter, sort, and counts. No database or UI access.

use std::cmp::Ordering;

use crate::error::AppError;
use crate::models::{CaptureStatus, NewRecord, Record};

/// Trims a table name and rejects an empty one.
pub fn clean_table_name(name: &str) -> Result<String, AppError> {
    let cleaned = name.trim();
    if cleaned.is_empty() {
        return Err(AppError::Validation("table name cannot be empty".into()));
    }
    Ok(cleaned.to_owned())
}

/// Trims all fields and checks that the roll number and name are present.
pub fn clean_record(record: &NewRecord) -> Result<NewRecord, AppError> {
    let roll = record.roll.trim();
    let name = record.name.trim();
    if roll.is_empty() {
        return Err(AppError::Validation("roll number cannot be empty".into()));
    }
    if name.is_empty() {
        return Err(AppError::Validation(format!("name is empty for roll '{roll}'")));
    }
    Ok(NewRecord {
        roll: roll.to_owned(),
        name: name.to_owned(),
        class_name: record.class_name.trim().to_owned(),
    })
}

/// Key used for duplicate detection: trimmed and case-insensitive.
pub fn roll_key(roll: &str) -> String {
    roll.trim().to_lowercase()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StatusFilter {
    #[default]
    All,
    Pending,
    Captured,
}

impl StatusFilter {
    pub fn matches(self, status: CaptureStatus) -> bool {
        match self {
            StatusFilter::All => true,
            StatusFilter::Pending => status == CaptureStatus::Pending,
            StatusFilter::Captured => status == CaptureStatus::Captured,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortKey {
    #[default]
    Roll,
    Name,
}

#[derive(Debug, Clone, Default)]
pub struct RosterQuery {
    pub search: String,
    pub status: StatusFilter,
    pub sort: SortKey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RosterCounts {
    pub total: usize,
    pub captured: usize,
    pub pending: usize,
}

pub fn counts(records: &[Record]) -> RosterCounts {
    let captured = records
        .iter()
        .filter(|r| r.status == CaptureStatus::Captured)
        .count();
    RosterCounts {
        total: records.len(),
        captured,
        pending: records.len() - captured,
    }
}

/// Compares rolls so that numeric rolls sort by value ("2" before "10"); other rolls compare as text.
pub fn compare_rolls(a: &str, b: &str) -> Ordering {
    match (a.trim().parse::<u64>(), b.trim().parse::<u64>()) {
        (Ok(x), Ok(y)) => x.cmp(&y),
        _ => a.trim().to_lowercase().cmp(&b.trim().to_lowercase()),
    }
}

/// Returns the records matching the query, in sorted order. The input slice is not modified.
pub fn apply_query<'a>(records: &'a [Record], query: &RosterQuery) -> Vec<&'a Record> {
    let needle = query.search.trim().to_lowercase();
    let mut visible: Vec<&Record> = records
        .iter()
        .filter(|r| query.status.matches(r.status))
        .filter(|r| {
            needle.is_empty()
                || r.roll.to_lowercase().contains(&needle)
                || r.name.to_lowercase().contains(&needle)
        })
        .collect();

    match query.sort {
        SortKey::Roll => visible.sort_by(|a, b| compare_rolls(&a.roll, &b.roll)),
        SortKey::Name => visible.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
    }
    visible
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{RecordId, TableId};

    fn record(id: i64, roll: &str, name: &str, captured: bool) -> Record {
        Record {
            id: RecordId(id),
            table_id: TableId(1),
            roll: roll.to_owned(),
            name: name.to_owned(),
            class_name: String::new(),
            status: CaptureStatus::from_flag(captured),
            photo_path: None,
        }
    }

    #[test]
    fn numeric_rolls_sort_by_value() {
        assert_eq!(compare_rolls("2", "10"), Ordering::Less);
        assert_eq!(compare_rolls("010", "9"), Ordering::Greater);
    }

    #[test]
    fn text_rolls_sort_case_insensitively() {
        assert_eq!(compare_rolls("a2", "A1"), Ordering::Greater);
    }

    #[test]
    fn clean_record_trims_and_rejects_empty_fields() {
        let ok = clean_record(&NewRecord {
            roll: " 5 ".into(),
            name: " Rahim Ahmed ".into(),
            class_name: " Class 1 ".into(),
        })
        .unwrap();
        assert_eq!(ok.roll, "5");
        assert_eq!(ok.name, "Rahim Ahmed");
        assert_eq!(ok.class_name, "Class 1");

        assert!(clean_record(&NewRecord { roll: " ".into(), name: "X".into(), class_name: String::new() }).is_err());
        assert!(clean_record(&NewRecord { roll: "1".into(), name: "  ".into(), class_name: String::new() }).is_err());
    }

    #[test]
    fn apply_query_filters_by_status_and_search() {
        let records = vec![
            record(1, "1", "Rahim", true),
            record(2, "2", "Karim", false),
            record(3, "3", "Rahima Begum", false),
        ];

        let pending = RosterQuery {
            status: StatusFilter::Pending,
            ..RosterQuery::default()
        };
        assert_eq!(apply_query(&records, &pending).len(), 2);

        let search = RosterQuery {
            search: "rahim".into(),
            ..RosterQuery::default()
        };
        let found = apply_query(&records, &search);
        assert_eq!(found.len(), 2);
    }

    #[test]
    fn apply_query_sorts_by_roll_numerically() {
        let records = vec![record(1, "10", "B", false), record(2, "2", "A", false)];
        let sorted = apply_query(&records, &RosterQuery::default());
        assert_eq!(sorted[0].roll, "2");
        assert_eq!(sorted[1].roll, "10");
    }

    #[test]
    fn counts_split_captured_and_pending() {
        let records = vec![record(1, "1", "A", true), record(2, "2", "B", false)];
        let c = counts(&records);
        assert_eq!((c.total, c.captured, c.pending), (2, 1, 1));
    }
}
