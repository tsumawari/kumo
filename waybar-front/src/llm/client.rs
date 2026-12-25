//! OpenAI-compatible HTTP client targeting local Basalt (`gemma4-26b`).
//!
//! Configuration:
//! - `KUMO_LLM_BASE_URL` (default `http://127.0.0.1:28477/v1`)
//! - `KUMO_LLM_MODEL`    (default `gemma4-26b`)
//! - `KUMO_LLM_API_KEY`  or `KUMO_LLM_API_KEY_FILE`
//!   (falls back to `/home/fabio/projects/llm-inference/gemma4-26b-basalt/data/api-key`)

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

const DEFAULT_BASE_URL: &str = "http://127.0.0.1:28477/v1";
const DEFAULT_MODEL: &str = "gemma4-26b";
const DEFAULT_KEY_FILE: &str = "/home/fabio/projects/llm-inference/gemma4-26b-basalt/data/api-key";
const LLM_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChatTurnMessage {
    pub role: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ToolCall>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl ChatTurnMessage {
    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: "system".into(),
            content: Some(content.into()),
            tool_calls: None,
            tool_call_id: None,
            name: None,
        }
    }

    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: "user".into(),
            content: Some(content.into()),
            tool_calls: None,
            tool_call_id: None,
            name: None,
        }
    }

    pub fn assistant(content: Option<String>, tool_calls: Option<Vec<ToolCall>>) -> Self {
        Self {
            role: "assistant".into(),
            content,
            tool_calls,
            tool_call_id: None,
            name: None,
        }
    }

    pub fn tool_result(
        tool_call_id: impl Into<String>,
        name: impl Into<String>,
        content: impl Into<String>,
    ) -> Self {
        Self {
            role: "tool".into(),
            content: Some(content.into()),
            tool_calls: None,
            tool_call_id: Some(tool_call_id.into()),
            name: Some(name.into()),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub function: ToolCallFunction,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ToolCallFunction {
    pub name: String,
    pub arguments: String,
}

#[derive(Serialize)]
struct ChatCompletionRequest<'a> {
    model: &'a str,
    messages: &'a [ChatTurnMessage],
    #[serde(skip_serializing_if = "Option::is_none")]
    tools: Option<&'a [Value]>,
    temperature: f32,
    top_p: f32,
    max_tokens: u32,
    reasoning_effort: &'a str,
}

#[derive(Debug, Deserialize)]
pub struct ChatCompletionResponse {
    pub choices: Vec<ChatChoice>,
}

#[derive(Debug, Deserialize)]
pub struct ChatChoice {
    pub message: ChatTurnMessage,
}

#[derive(Clone)]
pub struct LlmClient {
    base_url: String,
    model: String,
    api_key: Option<String>,
    agent: ureq::Agent,
}

impl LlmClient {
    pub fn from_env() -> Self {
        let base_url = env_non_empty("KUMO_LLM_BASE_URL")
            .unwrap_or_else(|| DEFAULT_BASE_URL.to_string());
        let model =
            env_non_empty("KUMO_LLM_MODEL").unwrap_or_else(|| DEFAULT_MODEL.to_string());
        let api_key = load_api_key();
        Self::new(base_url, model, api_key)
    }

    pub fn new(
        base_url: impl Into<String>,
        model: impl Into<String>,
        api_key: Option<String>,
    ) -> Self {
        let base_url = base_url.into().trim_end_matches('/').to_string();
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(LLM_TIMEOUT))
            .http_status_as_error(false)
            .build()
            .into();
        Self {
            base_url,
            model: model.into(),
            api_key,
            agent,
        }
    }

    pub fn endpoint_summary(&self) -> String {
        format!("{} ({})", self.model, self.base_url)
    }

    pub fn complete(
        &self,
        messages: &[ChatTurnMessage],
        tools: Option<&[Value]>,
    ) -> Result<ChatTurnMessage, String> {
        let url = format!("{}/chat/completions", self.base_url);
        let payload = ChatCompletionRequest {
            model: &self.model,
            messages,
            tools,
            temperature: 0.4,
            top_p: 0.95,
            max_tokens: 1024,
            reasoning_effort: "none",
        };

        let mut req = self.agent.post(&url);
        if let Some(key) = self.api_key.as_deref() {
            req = req.header("Authorization", &format!("Bearer {key}"));
        }

        let mut resp = req
            .send_json(&payload)
            .map_err(|e| format!("LLM server unreachable ({url}): {e}"))?;

        let status = resp.status().as_u16();
        if !(200..300).contains(&status) {
            let body = resp.body_mut().read_to_string().unwrap_or_default();
            return Err(format!("LLM HTTP {status}: {body}"));
        }

        let parsed: ChatCompletionResponse = resp
            .body_mut()
            .read_json()
            .map_err(|e| format!("invalid LLM JSON response: {e}"))?;

        parsed
            .choices
            .into_iter()
            .next()
            .map(|c| c.message)
            .ok_or_else(|| "LLM returned no choices".to_string())
    }
}

fn env_non_empty(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn load_api_key() -> Option<String> {
    if let Some(key) = env_non_empty("KUMO_LLM_API_KEY") {
        return Some(key);
    }
    let key_file = env_non_empty("KUMO_LLM_API_KEY_FILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_KEY_FILE));
    fs::read_to_string(key_file)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}
