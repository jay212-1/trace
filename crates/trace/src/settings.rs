//! Per-computer settings: recently opened projects and the last folder.
//! Stored in `<config dir>/trace/settings.json`; `TRACE_CONFIG_DIR`
//! points somewhere else (tests never touch the real settings).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Recent projects listed on the start page.
pub const MAX_RECENT: usize = 10;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub recent: Vec<PathBuf>,
    pub last_dir: Option<PathBuf>,
}

/// The settings folder.
pub fn config_dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("TRACE_CONFIG_DIR") {
        return Some(PathBuf::from(d));
    }
    Some(dirs::config_dir()?.join("trace"))
}

/// Where an untitled project is autosaved.
pub fn untitled_autosave() -> Option<PathBuf> {
    Some(config_dir()?.join("untitled.sigtrace.autosave"))
}

/// Untitled projects that were not saved last time, set aside at start so
/// that the next untitled project does not write over them. Newest first.
pub fn set_aside() -> Vec<PathBuf> {
    let Some(dir) = config_dir() else {
        return Vec::new();
    };
    let mut found: Vec<(u64, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter_map(|p| {
            let made = p
                .file_name()?
                .to_str()?
                .strip_prefix(ASIDE)?
                .strip_suffix(".sigtrace.autosave")?
                .parse()
                .ok()?;
            Some((made, p))
        })
        .collect();
    found.sort();
    found.into_iter().rev().map(|x| x.1).collect()
}

const ASIDE: &str = "untitled-";

/// Set the untitled autosave of last time aside (at start).
pub fn set_untitled_aside() {
    let (Some(from), Some(dir)) = (untitled_autosave(), config_dir()) else {
        return;
    };
    if !from.is_file() {
        return;
    }
    let mut made = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let name = |n: u64| dir.join(format!("{ASIDE}{n}.sigtrace.autosave"));
    while name(made).exists() {
        made += 1;
    }
    let _ = std::fs::rename(from, name(made));
}

impl Settings {
    pub fn load() -> Settings {
        config_dir()
            .map(|d| d.join("settings.json"))
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(dir) = config_dir() else { return };
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = tr_core::project::atomic_write(&dir.join("settings.json"), text.as_bytes());
        }
    }

    /// Put `path` first in the recent list.
    pub fn remember(&mut self, path: &Path) {
        self.recent.retain(|p| p != path);
        self.recent.insert(0, path.to_path_buf());
        self.recent.truncate(MAX_RECENT);
        self.last_dir = path.parent().map(Path::to_path_buf);
        self.save();
    }
}

/// The user's own racks.
pub fn load_racks() -> Vec<tr_core::rack::Kit> {
    config_dir()
        .and_then(|d| std::fs::read_to_string(d.join("racks.json")).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn save_racks(list: &[tr_core::rack::Kit]) -> Result<(), String> {
    let dir = config_dir().ok_or("no settings folder")?;
    let text = serde_json::to_string_pretty(list).map_err(|e| e.to_string())?;
    tr_core::project::atomic_write(&dir.join("racks.json"), text.as_bytes())
        .map_err(|e| e.to_string())
}

/// The user's own devices.
pub fn load_library() -> Vec<tr_core::model::Device> {
    config_dir()
        .and_then(|d| std::fs::read_to_string(d.join("library.json")).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn save_library(list: &[tr_core::model::Device]) -> Result<(), String> {
    let dir = config_dir().ok_or("no settings folder")?;
    let text = serde_json::to_string_pretty(list).map_err(|e| e.to_string())?;
    tr_core::project::atomic_write(&dir.join("library.json"), text.as_bytes())
        .map_err(|e| e.to_string())
}
