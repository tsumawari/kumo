//! Per-user unified settings API endpoints (`/api/users/{userID}/settings`).
//!
//! Syncs prompts/persona, rolling context window, daily auto-sync date,
//! shared LLM parameters, and all 10 gate/priority weights across devices.

use serde::{Deserialize, Serialize};

use crate::api::client::{ApiClient, ApiError};
use crate::api::weights::UserWeights;
use crate::profile::UserProfile;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UserSettings {
    #[serde(default, skip_serializing)]
    pub user_id: u64,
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
    pub last_auto_sync_date: String,
    #[serde(default = "default_temperature")]
    pub temperature: f32,
    #[serde(default = "default_max_tokens")]
    pub max_tokens: u32,

    pub importance_weight: f64,
    pub time_of_work_weight: f64,
    pub deadline_weight: f64,
    pub thresh_work: f64,
    pub importance_exponent: f64,
    pub pressure_component: f64,
    pub deadline_buffer: f64,
    pub enjoyment_weight: f64,
    pub slack_deadline_weight: f64,
    pub deadline_cap: f64,
}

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

impl UserSettings {
    pub fn to_profile(&self) -> UserProfile {
        let sync_date = self.last_auto_sync_date.trim();
        UserProfile {
            description: self.description.clone(),
            system_prompt_extra: self.system_prompt_extra.clone(),
            context_past_days: self.context_past_days,
            context_future_days: self.context_future_days,
            auto_sync_on_open: self.auto_sync_on_open,
            last_auto_sync_date: if sync_date.is_empty() {
                None
            } else {
                Some(sync_date.to_string())
            },
            temperature: self.temperature,
            max_tokens: self.max_tokens,
        }
    }

    pub fn to_weights(&self) -> UserWeights {
        UserWeights {
            user_id: self.user_id,
            importance_weight: self.importance_weight,
            time_of_work_weight: self.time_of_work_weight,
            deadline_weight: self.deadline_weight,
            thresh_work: self.thresh_work,
            importance_exponent: self.importance_exponent,
            pressure_component: self.pressure_component,
            deadline_buffer: self.deadline_buffer,
            enjoyment_weight: self.enjoyment_weight,
            slack_deadline_weight: self.slack_deadline_weight,
            deadline_cap: self.deadline_cap,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct SettingsPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system_prompt_extra: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context_past_days: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context_future_days: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto_sync_on_open: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_auto_sync_date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u32>,
}

impl From<&UserProfile> for SettingsPatch {
    fn from(p: &UserProfile) -> Self {
        Self {
            description: Some(p.description.clone()),
            system_prompt_extra: Some(p.system_prompt_extra.clone()),
            context_past_days: Some(p.context_past_days),
            context_future_days: Some(p.context_future_days),
            auto_sync_on_open: Some(p.auto_sync_on_open),
            last_auto_sync_date: Some(p.last_auto_sync_date.clone().unwrap_or_default()),
            temperature: Some(p.temperature),
            max_tokens: Some(p.max_tokens),
        }
    }
}

impl ApiClient {
    pub fn get_user_settings(&self, user_id: u64) -> Result<UserSettings, ApiError> {
        self.get_json(&format!("/api/users/{user_id}/settings"))
    }

    pub fn patch_user_settings(
        &self,
        user_id: u64,
        patch: &SettingsPatch,
    ) -> Result<UserSettings, ApiError> {
        self.patch_json(&format!("/api/users/{user_id}/settings"), patch)
    }

    #[allow(dead_code)]
    pub fn update_user_settings(
        &self,
        user_id: u64,
        settings: &UserSettings,
    ) -> Result<UserSettings, ApiError> {
        self.put_json(&format!("/api/users/{user_id}/settings"), settings)
    }

    #[allow(dead_code)]
    pub fn reset_user_settings(&self, user_id: u64) -> Result<UserSettings, ApiError> {
        self.delete_json(&format!("/api/users/{user_id}/settings"))
    }
}
