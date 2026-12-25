//! Persisted user profile (personality & priority preferences) for Kumo.
//!
//! Stored at `~/.config/kumo/profile.json` (override via `KUMO_PROFILE_PATH`).
//! Fed into Kumo's system prompt so it can infer task `priority`, `enjoyment`,
//! and `category` from how the user describes their personality and priorities.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct UserProfile {
    pub description: String,
}

impl UserProfile {
    pub fn config_path() -> PathBuf {
        if let Ok(custom) = std::env::var("KUMO_PROFILE_PATH") {
            if !custom.trim().is_empty() {
                return PathBuf::from(custom);
            }
        }
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        PathBuf::from(home)
            .join(".config")
            .join("kumo")
            .join("profile.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("create config dir: {e}"))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("serialize profile: {e}"))?;
        fs::write(&path, json).map_err(|e| format!("write {}: {e}", path.display()))
    }
}
