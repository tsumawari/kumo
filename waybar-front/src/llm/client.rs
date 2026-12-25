//! OpenAI-compatible HTTP client targeting local Basalt (`gemma4-26b`),
//! supporting both non-streaming and Server-Sent Events (`stream: true`) responses
//! including incremental `delta.content` and chunked `delta.tool_calls`.
//!
//! Configuration:
//! - `KUMO_LLM_BASE_URL` (default `http://127.0.0.1:28477/v1`)
//! - `KUMO_LLM_MODEL`    (default `gemma4-26b`)
//! - `KUMO_LLM_API_KEY`  or `KUMO_LLM_API_KEY_FILE`
//!   (falls back to `/home/fabio/projects/llm-inference/gemma4-26b-basalt/data/api-key`)

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Read};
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
    stream: bool,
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

#[derive(Debug, Deserialize)]
struct StreamChunk {
    #[serde(default)]
    choices: Vec<StreamChoice>,
}

#[derive(Debug, Deserialize)]
struct StreamChoice {
    #[serde(default)]
    delta: StreamDelta,
}

#[derive(Debug, Default, Deserialize)]
struct StreamDelta {
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    tool_calls: Option<Vec<StreamToolCallDelta>>,
}

#[derive(Debug, Deserialize)]
struct StreamToolCallDelta {
    #[serde(default)]
    index: usize,
    #[serde(default)]
    id: Option<String>,
    #[serde(rename = "type", default)]
    kind: Option<String>,
    #[serde(default)]
    function: Option<StreamToolCallFnDelta>,
}

#[derive(Debug, Deserialize)]
struct StreamToolCallFnDelta {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    arguments: Option<String>,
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

    #[allow(dead_code)]
    pub fn complete(
        &self,
        messages: &[ChatTurnMessage],
        tools: Option<&[Value]>,
    ) -> Result<ChatTurnMessage, String> {
        let mut resp = self.send_request(messages, tools, false, 0.4, 1024)?;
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

    /// Streams a chat completion via SSE (`stream: true`), invoking `on_delta`
    /// for each assistant text token while also assembling any streamed tool calls.
    pub fn complete_streaming<F>(
        &self,
        messages: &[ChatTurnMessage],
        tools: Option<&[Value]>,
        temperature: f32,
        max_tokens: u32,
        on_delta: F,
    ) -> Result<ChatTurnMessage, String>
    where
        F: FnMut(&str),
    {
        let mut resp = self.send_request(messages, tools, true, temperature, max_tokens)?;
        let reader = resp.body_mut().as_reader();
        parse_sse_stream(reader, on_delta)
    }

    fn send_request(
        &self,
        messages: &[ChatTurnMessage],
        tools: Option<&[Value]>,
        stream: bool,
        temperature: f32,
        max_tokens: u32,
    ) -> Result<ureq::http::Response<ureq::Body>, String> {
        let url = format!("{}/chat/completions", self.base_url);
        let payload = ChatCompletionRequest {
            model: &self.model,
            messages,
            tools,
            stream,
            temperature,
            top_p: 0.95,
            max_tokens,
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
        Ok(resp)
    }
}

/// Parses an OpenAI-compatible SSE stream into a reconstructed `ChatTurnMessage`,
/// forwarding incremental text tokens to `on_delta` as they arrive.
pub fn parse_sse_stream<R: Read, F: FnMut(&str)>(
    reader: R,
    mut on_delta: F,
) -> Result<ChatTurnMessage, String> {
    let mut buf_reader = BufReader::new(reader);
    let mut line = String::new();
    let mut content = String::new();
    let mut tool_calls_map: BTreeMap<usize, ToolCall> = BTreeMap::new();

    loop {
        line.clear();
        let n = buf_reader
            .read_line(&mut line)
            .map_err(|e| format!("LLM stream read error: {e}"))?;
        if n == 0 {
            break;
        }
        let trimmed = line.trim();
        let Some(data) = trimmed.strip_prefix("data:") else {
            continue;
        };
        let data = data.trim();
        if data.is_empty() {
            continue;
        }
        if data == "[DONE]" {
            break;
        }

        let Ok(chunk) = serde_json::from_str::<StreamChunk>(data) else {
            continue;
        };
        let Some(choice) = chunk.choices.into_iter().next() else {
            continue;
        };

        if let Some(text) = choice.delta.content {
            if !text.is_empty() {
                content.push_str(&text);
                on_delta(&text);
            }
        }

        if let Some(tc_deltas) = choice.delta.tool_calls {
            for d in tc_deltas {
                let entry = tool_calls_map.entry(d.index).or_insert_with(|| ToolCall {
                    id: format!("call_{}", d.index),
                    kind: "function".to_string(),
                    function: ToolCallFunction {
                        name: String::new(),
                        arguments: String::new(),
                    },
                });
                if let Some(id) = d.id {
                    if !id.is_empty() {
                        entry.id = id;
                    }
                }
                if let Some(kind) = d.kind {
                    if !kind.is_empty() {
                        entry.kind = kind;
                    }
                }
                if let Some(func) = d.function {
                    if let Some(name) = func.name {
                        entry.function.name.push_str(&name);
                    }
                    if let Some(args) = func.arguments {
                        entry.function.arguments.push_str(&args);
                    }
                }
            }
        }
    }

    let tool_calls = if tool_calls_map.is_empty() {
        None
    } else {
        Some(tool_calls_map.into_values().collect())
    };
    let final_content = if content.is_empty() {
        None
    } else {
        Some(content)
    };

    Ok(ChatTurnMessage::assistant(final_content, tool_calls))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sse_stream_with_content_and_tool_calls() {
        let sse = concat!(
            "data: {\"choices\":[{\"delta\":{\"content\":\"Hello \"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"Fabio!\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"tc_1\",\"type\":\"function\",\"function\":{\"name\":\"add_time\",\"arguments\":\"{\\\"days\\\":\"}}]}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"2}\"}}]}}]}\n\n",
            "data: [DONE]\n\n",
        );

        let mut chunks = Vec::new();
        let msg = parse_sse_stream(sse.as_bytes(), |c| chunks.push(c.to_string()))
            .expect("parsed SSE");

        assert_eq!(chunks, vec!["Hello ", "Fabio!"]);
        assert_eq!(msg.content.as_deref(), Some("Hello Fabio!"));
        let calls = msg.tool_calls.expect("tool calls assembled");
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].id, "tc_1");
        assert_eq!(calls[0].function.name, "add_time");
        assert_eq!(calls[0].function.arguments, "{\"days\":2}");
    }
}
