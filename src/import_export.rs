//! CSV import and export. Import validates every row and reports problems instead of stopping at the first one.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

use crate::error::AppError;
use crate::models::{NewRecord, Record};
use crate::roster::{clean_record, roll_key};

/// A row rejected during import, with its line number in the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowIssue {
    pub line: u64,
    pub message: String,
}

#[derive(Debug, Default)]
pub struct ImportReport {
    /// Valid, unique records ready to be saved.
    pub rows: Vec<NewRecord>,
    /// Rows rejected because a required field is missing or invalid.
    pub issues: Vec<RowIssue>,
    /// Roll numbers that appeared again later in the file. Only the first occurrence is kept.
    pub duplicates: Vec<String>,
}

const ROLL_HEADERS: &[&str] = &["roll", "id", "id / roll", "roll no", "roll number"];
const NAME_HEADERS: &[&str] = &["name", "full name"];
const CLASS_HEADERS: &[&str] = &["class", "category", "category / class", "class / category"];

pub fn read_csv_file(path: &Path) -> Result<ImportReport, AppError> {
    let bytes = fs::read(path)?;
    let text = String::from_utf8(bytes).map_err(|_| {
        AppError::Validation(
            "the CSV file must be UTF-8 encoded (in Excel, choose 'CSV UTF-8' when saving)".into(),
        )
    })?;
    parse_csv_str(&text)
}

pub fn parse_csv_str(text: &str) -> Result<ImportReport, AppError> {
    // Excel writes a byte-order mark at the start of UTF-8 files. Remove it so the first header matches.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .from_reader(text.as_bytes());

    let headers = reader.headers()?.clone();
    let find = |names: &[&str]| -> Option<usize> {
        headers.iter().position(|h| {
            let key = h.trim().to_lowercase();
            names.contains(&key.as_str())
        })
    };

    let roll_col = find(ROLL_HEADERS).ok_or_else(|| {
        AppError::Validation("CSV needs a roll column named 'roll', 'id', or 'roll no'".into())
    })?;
    let name_col = find(NAME_HEADERS)
        .ok_or_else(|| AppError::Validation("CSV needs a 'name' column".into()))?;
    let class_col = find(CLASS_HEADERS);

    let mut report = ImportReport::default();
    let mut seen_rolls = HashSet::new();

    for result in reader.records() {
        let row = result?;
        let line = row.position().map_or(0, |p| p.line());

        let candidate = NewRecord {
            roll: row.get(roll_col).unwrap_or("").to_owned(),
            name: row.get(name_col).unwrap_or("").to_owned(),
            class_name: class_col.and_then(|c| row.get(c)).unwrap_or("").to_owned(),
        };

        // Skip completely empty lines silently.
        if candidate.roll.trim().is_empty() && candidate.name.trim().is_empty() {
            continue;
        }

        let cleaned = match clean_record(&candidate) {
            Ok(record) => record,
            Err(e) => {
                report.issues.push(RowIssue {
                    line,
                    message: e.to_string(),
                });
                continue;
            }
        };

        if !seen_rolls.insert(roll_key(&cleaned.roll)) {
            report.duplicates.push(cleaned.roll);
            continue;
        }
        report.rows.push(cleaned);
    }

    Ok(report)
}

/// Writes records to a CSV file with a UTF-8 byte-order mark, so Excel shows Bangla names correctly.
pub fn write_csv(path: &Path, records: &[&Record]) -> Result<(), AppError> {
    let mut file = File::create(path)?;
    file.write_all(b"\xEF\xBB\xBF")?;

    let mut writer = csv::Writer::from_writer(file);
    writer.write_record(["roll", "name", "class", "status"])?;
    for record in records {
        writer.write_record([
            record.roll.as_str(),
            record.name.as_str(),
            record.class_name.as_str(),
            record.status.label(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bom_and_mixed_case_headers() {
        let text = "\u{feff}Roll,Full Name,Category\n1,Rahim,Class 1\n2,Karim,Class 1\n";
        let report = parse_csv_str(text).unwrap();
        assert_eq!(report.rows.len(), 2);
        assert_eq!(report.rows[0].name, "Rahim");
        assert_eq!(report.rows[0].class_name, "Class 1");
        assert!(report.issues.is_empty());
    }

    #[test]
    fn reports_invalid_rows_with_line_numbers() {
        let text = "roll,name\n1,Rahim\n,Missing Roll\n3,\n";
        let report = parse_csv_str(text).unwrap();
        assert_eq!(report.rows.len(), 1);
        assert_eq!(report.issues.len(), 2);
        assert_eq!(report.issues[0].line, 3);
        assert_eq!(report.issues[1].line, 4);
    }

    #[test]
    fn keeps_first_duplicate_and_reports_the_rest() {
        let text = "roll,name\nA1,Rahim\na1,Karim\n2,Rafiq\n";
        let report = parse_csv_str(text).unwrap();
        assert_eq!(report.rows.len(), 2);
        assert_eq!(report.duplicates, vec!["a1".to_owned()]);
    }

    #[test]
    fn missing_roll_column_is_an_error() {
        let err = parse_csv_str("name,class\nRahim,1\n").unwrap_err();
        assert!(matches!(err, AppError::Validation(_)));
    }

    #[test]
    fn bangla_names_survive_round_trip() {
        use crate::models::{CaptureStatus, RecordId, TableId};
        let records = vec![Record {
            id: RecordId(1),
            table_id: TableId(1),
            roll: "1".into(),
            name: "রহিম আহমেদ".into(),
            class_name: "প্লে গ্রুপ".into(),
            status: CaptureStatus::Pending,
            photo_path: None,
        }];
        let refs: Vec<&Record> = records.iter().collect();
        let path = std::env::temp_dir().join("spm_bangla_roundtrip.csv");
        write_csv(&path, &refs).unwrap();
        let report = read_csv_file(&path).unwrap();
        let _ = fs::remove_file(&path);
        assert_eq!(report.rows[0].name, "রহিম আহমেদ");
        assert_eq!(report.rows[0].class_name, "প্লে গ্রুপ");
    }
}
