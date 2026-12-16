//! Per-vault preferences. Notes remain ordinary Markdown files.

use std::{collections::HashSet, fs, io, path::Path};

use serde::{Deserialize, Serialize};

pub const MIN_BACKUP_SECS: u64 = 10;
pub const MAX_BACKUP_SECS: u64 = 24 * 60 * 60;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub version: u8,
    pub backup: BackupSettings,
    /// Folder names whose Home pane opens as a calendar.
    pub calendar_folders: HashSet<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: 1,
            backup: BackupSettings::default(),
            calendar_folders: HashSet::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct BackupSettings {
    pub enabled: bool,
    /// Quiet time after the last successful save before a Git snapshot.
    pub interval_seconds: u64,
}

impl Default for BackupSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            interval_seconds: 120,
        }
    }
}

impl Settings {
    pub fn load(root: &Path) -> io::Result<Self> {
        let path = root.join(".notrium/settings.json");
        let data = match fs::read(path) {
            Ok(data) => data,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(error),
        };
        let settings: Self = serde_json::from_slice(&data).map_err(io::Error::other)?;
        if settings.version != 1
            || !(MIN_BACKUP_SECS..=MAX_BACKUP_SECS).contains(&settings.backup.interval_seconds)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "unsupported settings version or backup interval",
            ));
        }
        Ok(settings)
    }

    pub fn save(&self, root: &Path) -> io::Result<()> {
        let directory = root.join(".notrium");
        fs::create_dir_all(&directory)?;
        // Local preferences and generated caches stay out of the note history.
        let ignore = directory.join(".gitignore");
        if !ignore.exists() {
            fs::write(ignore, "*\n")?;
        }
        let content = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        let staging = directory.join(format!(".settings-{}.tmp", std::process::id()));
        fs::write(&staging, content)?;
        fs::rename(staging, directory.join("settings.json"))?;
        Ok(())
    }
}

/// A command interval such as `30s`, `5m`, or `1h`.
pub fn parse_interval(value: &str) -> Option<u64> {
    let value = value.trim();
    let unit = value.chars().last()?;
    let number = value.strip_suffix(unit)?;
    let factor = match unit {
        's' => 1,
        'm' => 60,
        'h' => 3600,
        _ => return None,
    };
    let seconds = number.parse::<u64>().ok()?.checked_mul(factor)?;
    (MIN_BACKUP_SECS..=MAX_BACKUP_SECS)
        .contains(&seconds)
        .then_some(seconds)
}

pub fn display_interval(seconds: u64) -> String {
    if seconds.is_multiple_of(3600) {
        format!("{}h", seconds / 3600)
    } else if seconds.is_multiple_of(60) {
        format!("{}m", seconds / 60)
    } else {
        format!("{seconds}s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_round_trip_and_intervals_are_bounded() {
        let root = std::env::temp_dir().join(format!("notrium-settings-{}", std::process::id()));
        let mut settings = Settings::default();
        settings.backup.enabled = true;
        settings.backup.interval_seconds = parse_interval("5m").unwrap();
        settings.calendar_folders.insert("Daily".into());
        settings.save(&root).unwrap();
        let loaded = Settings::load(&root).unwrap();
        assert!(loaded.backup.enabled);
        assert_eq!(loaded.backup.interval_seconds, 300);
        assert!(loaded.calendar_folders.contains("Daily"));
        assert_eq!(display_interval(300), "5m");
        assert_eq!(parse_interval("9s"), None);
        assert_eq!(parse_interval("25h"), None);
        assert_eq!(parse_interval("５m"), None);
        fs::remove_dir_all(root).unwrap();
    }
}
