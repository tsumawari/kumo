//! OpenAI-compatible HTTP client (SSE streaming + tool calls) for remote Basalt / OpenAI servers.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read};
use std::time::Duration;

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
    #[serde(skip_serializing_if = "Option::is_none")]
    reasoning_effort: Option<&'a str>,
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
pub struct RemoteLlmClient {
    base_url: String,
    model: String,
    api_key: Option<String>,
    agent: ureq::Agent,
}

impl RemoteLlmClient {
    pub fn new(
        base_url: impl Into<String>,
        model: impl Into<String>,
        api_key: Option<String>,
    ) -> Self {
        let base_url = base_url.into().trim().trim_end_matches('/').to_string();
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(LLM_TIMEOUT))
            .http_status_as_error(false)
            .build()
            .into();
        Self {
            base_url,
            model: model.into(),
            api_key: api_key
                .map(|k| k.trim().to_string())
                .filter(|k| !k.is_empty()),
            agent,
        }
    }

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
        let url = format!("{}/chat/completions", self.base_url);
        let payload = ChatCompletionRequest {
            model: &self.model,
            messages,
            tools,
            stream: true,
            temperature,
            top_p: 0.95,
            max_tokens,
            reasoning_effort: Some("none"),
        };

        let mut req = self.agent.post(&url);
        if let Some(key) = self.api_key.as_deref() {
            req = req.header("Authorization", &format!("Bearer {key}"));
        }

        let mut resp = req
            .send_json(&payload)
            .map_err(|e| format!("Remote LLM unreachable ({url}): {e}"))?;

        let status = resp.status().as_u16();
        if !(200..300).contains(&status) {
            let body = resp.body_mut().read_to_string().unwrap_or_default();
            return Err(format!("Remote LLM HTTP {status}: {body}"));
        }

        parse_sse_stream(resp.body_mut().as_reader(), on_delta)
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sse_text_and_tool_calls() {
        let sse = concat!(
            "data: {\"choices\":[{\"delta\":{\"content\":\"Hi \"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"c1\",\"type\":\"function\",\"function\":{\"name\":\"add_time\",\"arguments\":\"{\\\"days\\\":1}\"}}]}}]}\n\n",
            "data: [DONE]\n\n"
        );
        let mut out = String::new();
        let msg = parse_sse_stream(sse.as_bytes(), |d| out.push_str(d)).unwrap();
        assert_eq!(out, "Hi ");
        assert_eq!(msg.tool_calls.unwrap()[0].function.name, "add_time");
    }
}
