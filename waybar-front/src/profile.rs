//! Persisted Kumo user settings & profile (`~/.config/kumo/profile.json`).
//!
//! Stores:
//! - `description`: user personality & priorities (helps Kumo infer task priority/enjoyment)
//! - `system_prompt_extra`: custom extra instructions/context appended to Kumo's system prompt
//! - `context_past_days` / `context_future_days`: rolling window for Beeper, Gmail, tasks & events
//! - `auto_sync_on_open`: whether the first open each day auto-scans Beeper/Gmail
//! - `last_auto_sync_date`: local `YYYY-MM-DD` of the last completed daily scan
//! - `temperature` / `max_tokens`: LLM generation settings passed to Basalt

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

fn default_past_days() -> i32 {
    3
}
fn default_future_days() -> i32 {
    14
}
fn default_auto_sync() -> bool {
    true
}
fn default_temperature() -> f32 {
    0.4
}
fn default_max_tokens() -> u32 {
    1024
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UserProfile {
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub system_prompt_extra: String,
    #[serde(default = "default_past_days")]
    pub context_past_days: i32,
    #[serde(default = "default_future_days")]
    pub context_future_days: i32,
    #[serde(default = "default_auto_sync")]
    pub auto_sync_on_open: bool,
    #[serde(default)]
    pub last_auto_sync_date: Option<String>,
    #[serde(default = "default_temperature")]
    pub temperature: f32,
    #[serde(default = "default_max_tokens")]
    pub max_tokens: u32,
}

impl Default for UserProfile {
    fn default() -> Self {
        Self {
            description: String::new(),
            system_prompt_extra: String::new(),
            context_past_days: default_past_days(),
            context_future_days: default_future_days(),
            auto_sync_on_open: default_auto_sync(),
            last_auto_sync_date: None,
            temperature: default_temperature(),
            max_tokens: default_max_tokens(),
        }
    }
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
