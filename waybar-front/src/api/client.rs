//! Shared HTTP transport, base URL configuration, and JSON/error handling.

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::fmt;
use std::sync::{Arc, RwLock};
use std::time::Duration;

const DEFAULT_API_URL: &str = "http://127.0.0.1:47821";
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug)]
pub enum ApiError {
    Transport(String),
    Http { status: u16, message: String },
    Decode(String),
    InvalidDomain(String),
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(msg) => write!(f, "backend unreachable: {msg}"),
            Self::Http { status, message } => write!(f, "API error ({status}): {message}"),
            Self::Decode(msg) => write!(f, "invalid API response: {msg}"),
            Self::InvalidDomain(msg) => write!(f, "invalid domain data: {msg}"),
        }
    }
}

impl std::error::Error for ApiError {}

#[derive(Deserialize)]
struct ErrorBody {
    error: String,
}

/// Reusable HTTP client for the Kumo Go backend (`KUMO_API_URL`, default `:47821`).
#[derive(Clone)]
pub struct ApiClient {
    base_url: Arc<RwLock<String>>,
    agent: ureq::Agent,
}

impl ApiClient {
    #[allow(dead_code)]
    pub fn from_env() -> Self {
        let base = std::env::var("KUMO_API_URL")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_API_URL.to_string());
        Self::new(base)
    }

    pub fn new(base_url: impl Into<String>) -> Self {
        let base_url = base_url.into().trim().trim_end_matches('/').to_string();
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(DEFAULT_TIMEOUT))
            .http_status_as_error(false)
            .build()
            .into();
        Self {
            base_url: Arc::new(RwLock::new(base_url)),
            agent,
        }
    }

    pub fn base_url(&self) -> String {
        self.base_url
            .read()
            .map(|g| g.clone())
            .unwrap_or_else(|_| DEFAULT_API_URL.to_string())
    }

    pub fn set_base_url(&self, base_url: impl Into<String>) {
        let cleaned = base_url.into().trim().trim_end_matches('/').to_string();
        if !cleaned.is_empty() {
            if let Ok(mut guard) = self.base_url.write() {
                *guard = cleaned;
            }
        }
    }

    /// Checks whether the Go backend `/health` endpoint is reachable.
    #[allow(dead_code)]
    pub fn is_healthy(&self) -> bool {
        self.agent
            .get(&self.url("/health"))
            .call()
            .map(|resp| resp.status().as_u16() == 200)
            .unwrap_or(false)
    }

    pub(crate) fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url(), path)
    }

    pub(crate) fn get_json_with_query<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, &str)],
    ) -> Result<T, ApiError> {
        let mut req = self.agent.get(&self.url(path));
        for (k, v) in query {
            req = req.query(*k, *v);
        }
        let resp = req
            .call()
            .map_err(|e| ApiError::Transport(e.to_string()))?;
        parse_json_response(resp)
    }

    pub(crate) fn get_json<T: DeserializeOwned>(&self, path: &str) -> Result<T, ApiError> {
        let resp = self
            .agent
            .get(&self.url(path))
            .call()
            .map_err(|e| ApiError::Transport(e.to_string()))?;
        parse_json_response(resp)
    }

    pub(crate) fn post_json<B: Serialize, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, ApiError> {
        let resp = self
            .agent
            .post(&self.url(path))
            .send_json(body)
            .map_err(|e| ApiError::Transport(e.to_string()))?;
        parse_json_response(resp)
    }

    pub(crate) fn put_json<B: Serialize, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, ApiError> {
        let resp = self
            .agent
            .put(&self.url(path))
            .send_json(body)
            .map_err(|e| ApiError::Transport(e.to_string()))?;
        parse_json_response(resp)
    }

    pub(crate) fn delete_json<T: DeserializeOwned>(&self, path: &str) -> Result<T, ApiError> {
        let resp = self
            .agent
            .delete(&self.url(path))
            .call()
            .map_err(|e| ApiError::Transport(e.to_string()))?;
        parse_json_response(resp)
    }

    pub(crate) fn patch_json<B: Serialize, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, ApiError> {
        let resp = self
            .agent
            .patch(&self.url(path))
            .send_json(body)
            .map_err(|e| ApiError::Transport(e.to_string()))?;
        parse_json_response(resp)
    }

    pub(crate) fn delete_empty(&self, path: &str) -> Result<(), ApiError> {
        let resp = self
            .agent
            .delete(&self.url(path))
            .call()
            .map_err(|e| ApiError::Transport(e.to_string()))?;
        let status = resp.status().as_u16();
        if (200..300).contains(&status) {
            return Ok(());
        }
        Err(extract_http_error(status, resp))
    }
}

fn parse_json_response<T: DeserializeOwned>(
    mut resp: ureq::http::Response<ureq::Body>,
) -> Result<T, ApiError> {
    let status = resp.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(extract_http_error(status, resp));
    }
    resp.body_mut()
        .read_json::<T>()
        .map_err(|e| ApiError::Decode(e.to_string()))
}

fn extract_http_error(status: u16, mut resp: ureq::http::Response<ureq::Body>) -> ApiError {
    let text = resp.body_mut().read_to_string().unwrap_or_default();
    let message = serde_json::from_str::<ErrorBody>(&text)
        .map(|b| b.error)
        .unwrap_or_else(|_| {
            if text.trim().is_empty() {
                format!("HTTP {status}")
            } else {
                text
            }
        });
    ApiError::Http { status, message }
}
