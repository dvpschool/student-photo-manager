// These types are first used in Phase 3 (roster). Allowed to be unused until then.
#![allow(dead_code)]

/// Stable internal identifier for a roster record.
/// Row numbers and roll numbers can change, so they are never used as keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RecordId(pub i64);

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
}
