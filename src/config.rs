use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::AppError;

pub const DEFAULT_CONFIG_PATH: &str = "data/config.toml";

/// Persistent application settings. Stored as TOML.
/// `#[serde(default)]` lets older or partial files load without failing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    /// Folder where captured photos are saved. Kept as text so the operator can edit it directly.
    pub output_dir: String,
    /// Filename template, for example `{CLASS}_{ROLL}_{NAME}`. Used from Phase 5.
    pub filename_template: String,
    /// File extension without the leading dot.
    pub file_extension: String,
    /// First number used by automatic sequencing.
    pub sequence_start: u32,
    /// Digits used for zero-padding sequence numbers.
    pub sequence_digits: u8,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            output_dir: "output".to_owned(),
            filename_template: "{CLASS}_{ROLL}_{NAME}".to_owned(),
            file_extension: "jpg".to_owned(),
            sequence_start: 1,
            sequence_digits: 3,
        }
    }
}

/// Loads settings from `path`. A missing file is not an error: defaults are returned.
pub fn load_or_default(path: impl AsRef<Path>) -> Result<AppConfig, AppError> {
    match fs::read_to_string(path.as_ref()) {
        Ok(text) => toml::from_str(&text).map_err(|e| AppError::ConfigParse(e.to_string())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(AppConfig::default()),
        Err(e) => Err(AppError::Io(e)),
    }
}

/// Saves settings atomically: write a temporary file first, then rename it over the target.
/// A crash during the write therefore cannot leave a half-written settings file behind.
pub fn save(config: &AppConfig, path: impl AsRef<Path>) -> Result<(), AppError> {
    let path = path.as_ref();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let text =
        toml::to_string_pretty(config).map_err(|e| AppError::ConfigWrite(e.to_string()))?;
    let tmp_path = path.with_extension("toml.tmp");
    fs::write(&tmp_path, text)?;
    fs::rename(&tmp_path, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_returns_defaults() {
        let dir = std::env::temp_dir().join("spm_config_missing_test");
        let loaded = load_or_default(dir.join("nope.toml")).unwrap();
        assert_eq!(loaded, AppConfig::default());
    }

    #[test]
    fn save_then_load_round_trips() {
        let dir = std::env::temp_dir().join("spm_config_roundtrip_test");
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("config.toml");

        let config = AppConfig {
            output_dir: "D:/Photos".to_owned(),
            sequence_start: 5,
            ..AppConfig::default()
        };
        save(&config, &path).unwrap();
        let loaded = load_or_default(&path).unwrap();
        assert_eq!(loaded, config);

        let _ = fs::remove_dir_all(&dir);
    }
}
