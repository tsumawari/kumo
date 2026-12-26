pub mod events;
pub mod tasks;

use crate::model::{SettingsPatch, User, UserSettings, UserWeights};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::time::Duration;

pub const DEFAULT_API_URL: &str = "http://127.0.0.1:47821";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiError {
    Http { status: u16, message: String },
    Transport(String),
    Decode(String),
    Domain(String),
    InvalidDomain(String),
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ApiError::Http { status, message } => write!(f, "HTTP {status}: {message}"),
            ApiError::Transport(e) => write!(f, "network error: {e}"),
            ApiError::Decode(e) => write!(f, "decode error: {e}"),
            ApiError::Domain(e) | ApiError::InvalidDomain(e) => write!(f, "validation error: {e}"),
        }
    }
}

impl std::error::Error for ApiError {}

#[derive(Deserialize)]
struct ErrorEnvelope {
    error: Option<String>,
}

#[derive(Clone)]
pub struct ApiClient {
    base_url: String,
    agent: ureq::Agent,
}

impl ApiClient {
    pub fn new(base_url: impl Into<String>) -> Self {
        let raw = base_url.into();
        let trimmed = raw.trim().trim_end_matches('/');
        let base_url = if trimmed.is_empty() {
            DEFAULT_API_URL.to_string()
        } else {
            trimmed.to_string()
        };
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(REQUEST_TIMEOUT))
            .http_status_as_error(false)
            .build()
            .into();
        Self { base_url, agent }
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub fn is_healthy(&self) -> bool {
        let url = format!("{}/health", self.base_url);
        match self.agent.get(&url).call() {
            Ok(resp) => resp.status().as_u16() == 200,
            Err(_) => false,
        }
    }

    pub(crate) fn get_json<T: DeserializeOwned>(&self, path: &str) -> Result<T, ApiError> {
        let url = format!("{}{path}", self.base_url);
        let resp = self
            .agent
            .get(&url)
            .call()
            .map_err(|e| ApiError::Transport(format!("GET {url}: {e}")))?;
        decode_response(resp)
    }

    pub(crate) fn post_json<B: Serialize, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, ApiError> {
        let url = format!("{}{path}", self.base_url);
        let resp = self
            .agent
            .post(&url)
            .send_json(body)
            .map_err(|e| ApiError::Transport(format!("POST {url}: {e}")))?;
        decode_response(resp)
    }

    pub(crate) fn patch_json<B: Serialize, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, ApiError> {
        let url = format!("{}{path}", self.base_url);
        let resp = self
            .agent
            .patch(&url)
            .send_json(body)
            .map_err(|e| ApiError::Transport(format!("PATCH {url}: {e}")))?;
        decode_response(resp)
    }

    pub(crate) fn put_json<B: Serialize, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, ApiError> {
        let url = format!("{}{path}", self.base_url);
        let resp = self
            .agent
            .put(&url)
            .send_json(body)
            .map_err(|e| ApiError::Transport(format!("PUT {url}: {e}")))?;
        decode_response(resp)
    }

    pub(crate) fn delete_empty(&self, path: &str) -> Result<(), ApiError> {
        let url = format!("{}{path}", self.base_url);
        let mut resp = self
            .agent
            .delete(&url)
            .call()
            .map_err(|e| ApiError::Transport(format!("DELETE {url}: {e}")))?;
        let status = resp.status().as_u16();
        if (200..300).contains(&status) {
            Ok(())
        } else {
            Err(error_from_status(status, &mut resp))
        }
    }

    pub(crate) fn delete_json<T: DeserializeOwned>(&self, path: &str) -> Result<T, ApiError> {
        let url = format!("{}{path}", self.base_url);
        let resp = self
            .agent
            .delete(&url)
            .call()
            .map_err(|e| ApiError::Transport(format!("DELETE {url}: {e}")))?;
        decode_response(resp)
    }

    // ── Users ────────────────────────────────────────────────────────────
    pub fn list_users(&self) -> Result<Vec<User>, ApiError> {
        self.get_json("/api/users")
    }

    pub fn get_user(&self, user_id: u64) -> Result<User, ApiError> {
        self.get_json(&format!("/api/users/{user_id}"))
    }

    pub fn create_user(&self, name: &str, email: &str) -> Result<User, ApiError> {
        #[derive(Serialize)]
        struct Body<'a> {
            name: &'a str,
            email: &'a str,
        }
        self.post_json("/api/users", &Body { name, email })
    }

    pub fn delete_user(&self, user_id: u64) -> Result<(), ApiError> {
        self.delete_empty(&format!("/api/users/{user_id}"))
    }

    pub fn ensure_default_user(&self) -> Result<User, ApiError> {
        let users = self.list_users()?;
        if let Some(first) = users.into_iter().next() {
            return Ok(first);
        }
        self.create_user("Fabio", "fabio@kumo.local")
    }

    // ── Weights & Unified Settings ───────────────────────────────────────
    pub fn get_user_weights(&self, user_id: u64) -> Result<UserWeights, ApiError> {
        self.get_json(&format!("/api/users/{user_id}/weights"))
    }

    pub fn update_user_weights(
        &self,
        user_id: u64,
        weights: &UserWeights,
    ) -> Result<UserWeights, ApiError> {
        self.put_json(&format!("/api/users/{user_id}/weights"), weights)
    }

    pub fn reset_user_weights(&self, user_id: u64) -> Result<UserWeights, ApiError> {
        self.delete_json(&format!("/api/users/{user_id}/weights"))
    }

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

    pub fn reset_user_settings(&self, user_id: u64) -> Result<UserSettings, ApiError> {
        self.delete_json(&format!("/api/users/{user_id}/settings"))
    }
}

fn decode_response<T: DeserializeOwned>(
    mut resp: ureq::http::Response<ureq::Body>,
) -> Result<T, ApiError> {
    let status = resp.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(error_from_status(status, &mut resp));
    }
    resp.body_mut()
        .read_json::<T>()
        .map_err(|e| ApiError::Decode(e.to_string()))
}

fn error_from_status(status: u16, resp: &mut ureq::http::Response<ureq::Body>) -> ApiError {
    let raw = resp.body_mut().read_to_string().unwrap_or_default();
    let msg = serde_json::from_str::<ErrorEnvelope>(&raw)
        .ok()
        .and_then(|e| e.error)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| {
            if raw.trim().is_empty() {
                format!("request failed with status {status}")
            } else {
                raw
            }
        });
    ApiError::Http {
        status,
        message: msg,
    }
}

pub(crate) fn encode_query_value(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 8);
    for b in raw.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                out.push_str(&format!("%{b:02X}"));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_encodes_rfc3339_offset() {
        assert_eq!(
            encode_query_value("2026-12-26T10:00:00+02:00"),
            "2026-12-26T10%3A00%3A00%2B02%3A00"
        );
    }
}
