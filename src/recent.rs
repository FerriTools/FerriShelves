use chrono::{Local, TimeZone};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecentLibrary {
    pub name: String,
    pub path: PathBuf,
    pub book_count: usize,
    pub last_opened_epoch: i64,
}

impl RecentLibrary {
    pub fn display_path(&self) -> String {
        let raw = self.path.display().to_string();
        if let Some(home) = std::env::var_os("HOME").map(|h| h.to_string_lossy().into_owned()) {
            if let Some(rest) = raw.strip_prefix(&home) {
                return format!("~{rest}");
            }
        }
        raw
    }

    pub fn display_date(&self) -> String {
        let now = Local::now();
        let Some(dt) = Local.timestamp_opt(self.last_opened_epoch, 0).single() else {
            return "—".to_owned();
        };
        let days = (now.date_naive() - dt.date_naive()).num_days();
        match days {
            0 => "Today".to_owned(),
            1 => "Yesterday".to_owned(),
            2..=364 => dt.format("%d %b").to_string(),
            _ => dt.format("%Y-%m-%d").to_string(),
        }
    }
}

fn config_file_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("ferrishelves").join("recent_libraries.json"))
}

fn legacy_config_file_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("bookcraft").join("recent_libraries.json"))
}

pub fn load_recent_libraries() -> Vec<RecentLibrary> {
    let Some(p) = config_file_path() else {
        return Vec::new();
    };
    let entries = load_recent_libraries_from(&p);
    if !entries.is_empty() {
        return entries;
    }
    if let Some(legacy) = legacy_config_file_path() {
        return load_recent_libraries_from(&legacy);
    }
    Vec::new()
}

pub fn load_recent_libraries_from(path: &Path) -> Vec<RecentLibrary> {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<RecentLibrary>>(&raw).unwrap_or_default()
}

pub fn save_recent_libraries(entries: &[RecentLibrary]) {
    let Some(p) = config_file_path() else {
        return;
    };
    save_recent_libraries_to(&p, entries);
}

pub fn save_recent_libraries_to(path: &Path, entries: &[RecentLibrary]) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(entries) {
        let _ = std::fs::write(path, json);
    }
}

pub fn upsert_recent_library(
    entries: &mut Vec<RecentLibrary>,
    name: String,
    dir: PathBuf,
    book_count: usize,
) {
    entries.retain(|e| e.path != dir);
    entries.insert(
        0,
        RecentLibrary {
            name,
            path: dir,
            book_count,
            last_opened_epoch: Local::now().timestamp(),
        },
    );
    entries.truncate(20);
}
