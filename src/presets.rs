//! Named presets stored in `~/.config/roll/presets.toml`.
//!
//! The file is user data: it may be missing or malformed, and it is only
//! written by the explicit preset-management commands.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// The contents of `presets.toml`.
#[derive(Serialize, Deserialize, Default)]
pub struct Presets {
    #[serde(default)]
    pub presets: HashMap<String, String>,
}

/// Where presets are stored.
#[must_use]
pub fn path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home)
        .join(".config")
        .join("roll")
        .join("presets.toml")
}

/// Read the presets file. A missing or malformed file gives no presets.
#[must_use]
pub fn load() -> Presets {
    let path = path();
    if !path.exists() {
        return Presets::default();
    }
    let content = std::fs::read_to_string(&path).unwrap_or_default();
    toml::from_str(&content).unwrap_or_default()
}

/// Write the presets file, creating its directory when needed.
///
/// # Errors
/// If the directory or file cannot be written.
pub fn save(presets: &Presets) -> Result<(), String> {
    let path = path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let content = toml::to_string(presets).map_err(|e| e.to_string())?;
    std::fs::write(&path, content).map_err(|e| e.to_string())?;
    Ok(())
}
