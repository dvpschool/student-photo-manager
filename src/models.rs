/// Stable internal identifier for a roster record. Row and roll numbers can change, so they are never used as keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RecordId(pub i64);

/// Stable internal identifier for a roster table (a class or group).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TableId(pub i64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    pub id: TableId,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureStatus {
    Pending,
    Captured,
}

impl CaptureStatus {
    pub fn label(self) -> &'static str {
        match self {
            CaptureStatus::Pending => "Pending",
            CaptureStatus::Captured => "Captured",
        }
    }

    pub fn from_flag(captured: bool) -> Self {
        if captured {
            CaptureStatus::Captured
        } else {
            CaptureStatus::Pending
        }
    }
}

/// A record as typed in or imported, before it is saved.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NewRecord {
    pub roll: String,
    pub name: String,
    pub class_name: String,
}

/// A saved roster record. `table_id` and `photo_path` are used from Phase 5 onwards.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)]
pub struct Record {
    pub id: RecordId,
    pub table_id: TableId,
    pub roll: String,
    pub name: String,
    pub class_name: String,
    pub status: CaptureStatus,
    pub photo_path: Option<String>,
}
