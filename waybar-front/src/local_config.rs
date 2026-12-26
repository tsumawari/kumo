use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Built-in LLM endpoints mirroring the Android Backend / LLM / Token settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LlmPreset {
    BasaltGemma26b,
    BasaltQwen4,
    CustomOpenAi,
}

impl Default for LlmPreset {
    fn default() -> Self {
        Self::BasaltGemma26b
    }
}

impl LlmPreset {
    pub fn default_base_url(self) -> &'static str {
        match self {
            Self::BasaltGemma26b => "http://127.0.0.1:28477/v1",
            Self::BasaltQwen4 => "http://127.0.0.1:28474/v1",
            Self::CustomOpenAi => "https://api.openai.com/v1",
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            Self::BasaltGemma26b => "gemma4-26b",
            Self::BasaltQwen4 => "qwen4",
            Self::CustomOpenAi => "gpt-4o-mini",
        }
    }

    pub fn default_key_file(self) -> Option<&'static str> {
        match self {
            Self::BasaltGemma26b => {
                Some("/home/fabio/projects/llm-inference/gemma4-26b-basalt/data/api-key")
            }
            Self::BasaltQwen4 => Some("/home/fabio/projects/llm-inference/basalt/data/api-key"),
            Self::CustomOpenAi => None,
        }
    }
}

/// Device-local settings for `waybar-front`, persisted as JSON with `0600` perms.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalConfig {
    #[serde(default)]
    pub backend_url: String,
    #[serde(default)]
    pub llm_preset: LlmPreset,
    #[serde(default)]
    pub llm_base_url: String,
    #[serde(default)]
    pub llm_model: String,
    #[serde(default)]
    pub llm_api_key: String,
    #[serde(default)]
    pub gmail_access_token: String,
    #[serde(default)]
    pub beeper_url: String,
    #[serde(default)]
    pub beeper_token: String,
}

fn env_trimmed(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn read_key_file(path: &str) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

impl Default for LocalConfig {
    fn default() -> Self {
        let preset = LlmPreset::default();
        Self {
            backend_url: env_trimmed("KUMO_API_URL").unwrap_or_default(),
            llm_preset: preset,
            llm_base_url: env_trimmed("KUMO_LLM_BASE_URL")
                .unwrap_or_else(|| preset.default_base_url().to_string()),
            llm_model: env_trimmed("KUMO_LLM_MODEL")
                .unwrap_or_else(|| preset.default_model().to_string()),
            llm_api_key: String::new(),
            gmail_access_token: String::new(),
            beeper_url: env_trimmed("KUMO_BEEPER_URL").unwrap_or_default(),
            beeper_token: String::new(),
        }
    }
}

impl LocalConfig {
    pub fn config_path() -> PathBuf {
        if let Some(path) = env_trimmed("KUMO_LOCAL_CONFIG_PATH") {
            return PathBuf::from(path);
        }
        let home = std::env::var_os("HOME").unwrap_or_else(|| "/root".into());
        PathBuf::from(home).join(".config/kumo/local_config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        let mut cfg = match fs::read_to_string(&path) {
            Ok(raw) => serde_json::from_str::<LocalConfig>(&raw).unwrap_or_default(),
            Err(_) => Self::default(),
        };
        let preset = cfg.llm_preset;
        if cfg.backend_url.trim().is_empty() {
            cfg.backend_url = env_trimmed("KUMO_API_URL").unwrap_or_default();
        }
        if cfg.llm_base_url.trim().is_empty() {
            cfg.llm_base_url = preset.default_base_url().to_string();
        }
        if cfg.llm_model.trim().is_empty() {
            cfg.llm_model = preset.default_model().to_string();
        }
        if cfg.beeper_url.trim().is_empty() {
            cfg.beeper_url = env_trimmed("KUMO_BEEPER_URL").unwrap_or_default();
        }
        cfg
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("create {}: {e}", parent.display()))?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(&path, json).map_err(|e| format!("write {}: {e}", path.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    pub fn resolved_llm_api_key(&self) -> Option<String> {
        if !self.llm_api_key.trim().is_empty() {
            return Some(self.llm_api_key.trim().to_string());
        }
        if let Some(key) = env_trimmed("KUMO_LLM_API_KEY") {
            return Some(key);
        }
        if let Some(file) = env_trimmed("KUMO_LLM_API_KEY_FILE") {
            if let Some(key) = read_key_file(&file) {
                return Some(key);
            }
        }
        self.llm_preset.default_key_file().and_then(read_key_file)
    }

    pub fn resolved_gmail_token(&self) -> Option<String> {
        if !self.gmail_access_token.trim().is_empty() {
            return Some(self.gmail_access_token.trim().to_string());
        }
        env_trimmed("KUMO_GMAIL_ACCESS_TOKEN")
    }

    pub fn resolved_beeper_token(&self) -> Option<String> {
        if !self.beeper_token.trim().is_empty() {
            return Some(self.beeper_token.trim().to_string());
        }
        env_trimmed("KUMO_BEEPER_TOKEN")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_defaults_match_android_settings() {
        assert_eq!(
            LlmPreset::default(),
            LlmPreset::BasaltGemma26b
        );
        assert_eq!(
            LlmPreset::BasaltQwen4.default_base_url(),
            "http://127.0.0.1:28474/v1"
        );
        assert_eq!(LlmPreset::CustomOpenAi.default_model(), "gpt-4o-mini");
        assert!(LlmPreset::CustomOpenAi.default_key_file().is_none());
        let mut cfg = LocalConfig::default();
        assert_eq!(cfg.llm_model, "gemma4-26b");
        assert_eq!(cfg.llm_base_url, "http://127.0.0.1:28477/v1");
        cfg.llm_api_key = "sk-explicit".into();
        assert_eq!(cfg.resolved_llm_api_key().as_deref(), Some("sk-explicit"));
    }

    #[test]
    fn save_then_load_roundtrip_fills_blanks() {
        let dir = std::env::temp_dir().join("kumo_local_config_test");
        let path = dir.join("local_config.json");
        unsafe { std::env::set_var("KUMO_LOCAL_CONFIG_PATH", &path); }
        let mut cfg = LocalConfig::default();
        cfg.backend_url = "http://127.0.0.1:8080".into();
        cfg.llm_preset = LlmPreset::CustomOpenAi;
        cfg.llm_base_url = String::new();
        cfg.llm_model = String::new();
        cfg.save().unwrap();
        let loaded = LocalConfig::load();
        assert_eq!(loaded.backend_url, "http://127.0.0.1:8080");
        assert_eq!(loaded.llm_preset, LlmPreset::CustomOpenAi);
        assert_eq!(loaded.llm_base_url, "https://api.openai.com/v1");
        assert_eq!(loaded.llm_model, "gpt-4o-mini");
        let _ = fs::remove_dir_all(&dir);
        unsafe { std::env::remove_var("KUMO_LOCAL_CONFIG_PATH"); }
    }
}
