//! Minimal stdio MCP server for orchestrating Qwen4-35B-A3B on local Basalt.
//!
//! Designed to minimize cloud orchestrator token usage:
//! - Reads `input_files` directly from disk so the orchestrator passes paths, not file contents.
//! - Keeps Qwen's reasoning enabled on Basalt for coding quality, while stripping thinking
//!   traces from tool responses by default so reasoning tokens never enter the orchestrator's context.
//! - Writes generated/edited files directly to disk (`qwen_write_file`, `qwen_edit_file`) and
//!   returns only compact line/byte/usage summaries.
//!
//! Environment variables:
//! - `BASALT_BASE_URL`     (default: `http://127.0.0.1:28474/v1`)
//! - `BASALT_MODEL`        (default: `qwen4`)
//! - `BASALT_API_KEY`      (optional override)
//! - `BASALT_API_KEY_FILE` (default: `/home/fabio/projects/llm-inference/basalt/data/api-key`)
//! - `BASALT_WORKSPACE`    (default: `/home/fabio/projects/kumo`)
//! - `BASALT_TIMEOUT_SECS` (default: `600`)

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::env;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

const DEFAULT_BASE_URL: &str = "http://127.0.0.1:28474/v1";
const DEFAULT_MODEL: &str = "qwen4";
const DEFAULT_API_KEY_FILE: &str = "/home/fabio/projects/llm-inference/basalt/data/api-key";
const DEFAULT_WORKSPACE: &str = "/home/fabio/projects/kumo";
const DEFAULT_DOCKER_CONTAINER: &str = "basalt";
const DEFAULT_TIMEOUT_SECS: u64 = 600;
const MAX_INPUT_FILE_BYTES: usize = 512 * 1024;

#[derive(Clone)]
struct Config {
    base_url: String,
    model: String,
    api_key: Option<String>,
    workspace: PathBuf,
    docker_container: Option<String>,
    timeout: Duration,
}

impl Config {
    fn from_env() -> Self {
        let base_url = env_non_empty("BASALT_BASE_URL")
            .unwrap_or_else(|| DEFAULT_BASE_URL.to_string())
            .trim_end_matches('/')
            .to_string();
        let model = env_non_empty("BASALT_MODEL").unwrap_or_else(|| DEFAULT_MODEL.to_string());
        let api_key = env_non_empty("BASALT_API_KEY").or_else(|| {
            let path = env_non_empty("BASALT_API_KEY_FILE")
                .unwrap_or_else(|| DEFAULT_API_KEY_FILE.to_string());
            fs::read_to_string(path)
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        });
        let workspace = env_non_empty("BASALT_WORKSPACE")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(DEFAULT_WORKSPACE));
        let workspace = fs::canonicalize(&workspace).unwrap_or(workspace);
        let docker_container = match env::var("BASALT_DOCKER_CONTAINER") {
            Ok(v) if v.trim().is_empty() => None,
            Ok(v) => Some(v.trim().to_string()),
            Err(_) => Some(DEFAULT_DOCKER_CONTAINER.to_string()),
        };
        let timeout_secs = env_non_empty("BASALT_TIMEOUT_SECS")
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(DEFAULT_TIMEOUT_SECS);
        Self {
            base_url,
            model,
            api_key,
            workspace,
            docker_container,
            timeout: Duration::from_secs(timeout_secs),
        }
    }
}

#[derive(Debug, Deserialize)]
struct JsonRpcRequest {
    #[allow(dead_code)]
    jsonrpc: Option<String>,
    id: Option<Value>,
    method: String,
    #[serde(default)]
    params: Value,
}

#[derive(Debug, Serialize)]
struct ChatMessage {
    role: String,
    content: String,
}

#[derive(Debug, Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    messages: &'a [ChatMessage],
    temperature: f32,
    max_tokens: u32,
    stream: bool,
}

#[derive(Debug, Deserialize)]
struct ChatResponse {
    choices: Vec<ChatChoice>,
    #[serde(default)]
    usage: Option<Usage>,
}

#[derive(Debug, Deserialize)]
struct ChatChoice {
    message: ChatChoiceMessage,
    #[serde(default)]
    finish_reason: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ChatChoiceMessage {
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    reasoning_content: Option<String>,
    #[serde(default)]
    reasoning: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Usage {
    #[serde(default)]
    prompt_tokens: Option<u64>,
    #[serde(default)]
    completion_tokens: Option<u64>,
    #[serde(default)]
    total_tokens: Option<u64>,
}

struct CompletionResult {
    content: String,
    reasoning: Option<String>,
    finish_reason: Option<String>,
    usage_summary: String,
}

struct BasaltClient {
    config: Config,
    agent: ureq::Agent,
}

impl BasaltClient {
    fn new(config: Config) -> Self {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(config.timeout))
            .http_status_as_error(false)
            .build()
            .into();
        Self { config, agent }
    }

    fn complete(
        &self,
        messages: &[ChatMessage],
        temperature: f32,
        max_tokens: u32,
    ) -> Result<CompletionResult, String> {
        let url = format!("{}/chat/completions", self.config.base_url);
        let body = ChatRequest {
            model: &self.config.model,
            messages,
            temperature,
            max_tokens,
            stream: false,
        };

        let (status, raw) = match self.send_http(&url, &body) {
            Ok(pair) => pair,
            Err(http_err) => {
                if let Some(container) = self.config.docker_container.as_deref() {
                    self.send_via_docker(container, &body).map_err(|docker_err| {
                        format!("{http_err}; docker fallback ({container}) also failed: {docker_err}")
                    })?
                } else {
                    return Err(http_err);
                }
            }
        };

        if !(200..300).contains(&status) {
            return Err(format!("Basalt HTTP {status}: {raw}"));
        }

        let parsed: ChatResponse = serde_json::from_str(&raw)
            .map_err(|e| format!("invalid Basalt JSON response: {e}"))?;
        let choice = parsed
            .choices
            .into_iter()
            .next()
            .ok_or_else(|| "Basalt returned no choices".to_string())?;

        let raw_content = choice.message.content.unwrap_or_default();
        let (inline_reasoning, clean_content) = split_inline_think(&raw_content);
        let reasoning = choice
            .message
            .reasoning_content
            .or(choice.message.reasoning)
            .or(inline_reasoning)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let usage_summary = match parsed.usage {
            Some(u) => format!(
                "tokens: prompt={}, completion={}, total={}",
                u.prompt_tokens
                    .map(|n| n.to_string())
                    .unwrap_or_else(|| "?".into()),
                u.completion_tokens
                    .map(|n| n.to_string())
                    .unwrap_or_else(|| "?".into()),
                u.total_tokens
                    .map(|n| n.to_string())
                    .unwrap_or_else(|| "?".into()),
            ),
            None => "tokens: unknown".to_string(),
        };

        Ok(CompletionResult {
            content: clean_content,
            reasoning,
            finish_reason: choice.finish_reason,
            usage_summary,
        })
    }

    fn send_http(&self, url: &str, body: &ChatRequest<'_>) -> Result<(u16, String), String> {
        let mut req = self.agent.post(url);
        if let Some(key) = self.config.api_key.as_deref() {
            req = req.header("Authorization", &format!("Bearer {key}"));
        }
        let mut resp = req
            .send_json(body)
            .map_err(|e| format!("Basalt unreachable at {url}: {e}"))?;
        let status = resp.status().as_u16();
        let raw = resp
            .body_mut()
            .read_to_string()
            .map_err(|e| format!("failed reading Basalt response body: {e}"))?;
        Ok((status, raw))
    }

    /// Fallback when the caller runs inside an isolated VPN network namespace (e.g. `wg-proton`)
    /// where host `127.0.0.1:28474` is unreachable, while `/var/run/docker.sock` is accessible.
    fn send_via_docker(
        &self,
        container: &str,
        body: &ChatRequest<'_>,
    ) -> Result<(u16, String), String> {
        let payload =
            serde_json::to_vec(body).map_err(|e| format!("failed serializing request: {e}"))?;
        let timeout_secs = self.config.timeout.as_secs();
        let py_script = r#"
import sys, urllib.request, urllib.error, os
data = sys.stdin.buffer.read()
key = open('/data/api-key').read().strip() if os.path.exists('/data/api-key') else ''
headers = {'Content-Type': 'application/json'}
if key:
    headers['Authorization'] = 'Bearer ' + key
req = urllib.request.Request('http://127.0.0.1:8080/v1/chat/completions', data=data, headers=headers, method='POST')
try:
    with urllib.request.urlopen(req, timeout=__TIMEOUT__) as r:
        sys.stdout.write(str(r.status) + '\n')
        sys.stdout.flush()
        sys.stdout.buffer.write(r.read())
except urllib.error.HTTPError as e:
    sys.stdout.write(str(e.code) + '\n')
    sys.stdout.flush()
    sys.stdout.buffer.write(e.read())
"#
        .replace("__TIMEOUT__", &timeout_secs.to_string());

        let docker_bin = if Path::new("/run/current-system/sw/bin/docker").exists() {
            "/run/current-system/sw/bin/docker"
        } else {
            "docker"
        };

        let mut child = Command::new(docker_bin)
            .args(["exec", "-i", container, "/usr/bin/python3", "-c", &py_script])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("failed spawning {docker_bin}: {e}"))?;

        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(&payload)
                .map_err(|e| format!("failed writing payload to docker exec stdin: {e}"))?;
        }

        let output = child
            .wait_with_output()
            .map_err(|e| format!("failed waiting on docker exec: {e}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("docker exec exited {}: {stderr}", output.status));
        }

        let stdout = String::from_utf8(output.stdout)
            .map_err(|e| format!("non-UTF8 response from docker exec: {e}"))?;
        let (status_line, body_str) = stdout
            .split_once('\n')
            .ok_or_else(|| format!("unexpected docker exec output: {stdout}"))?;
        let status = status_line
            .trim()
            .parse::<u16>()
            .map_err(|e| format!("invalid status '{status_line}': {e}"))?;
        Ok((status, body_str.to_string()))
    }
}

fn main() {
    let config = Config::from_env();
    let client = BasaltClient::new(config);

    let stdin = io::stdin();
    let mut stdout = io::stdout();

    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(e) => {
                eprintln!("basalt-mcp: stdin read error: {e}");
                break;
            }
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let req: JsonRpcRequest = match serde_json::from_str(trimmed) {
            Ok(r) => r,
            Err(e) => {
                let err = json_rpc_error(Value::Null, -32700, format!("Parse error: {e}"));
                write_response(&mut stdout, &err);
                continue;
            }
        };

        // Notifications have no `id` and must not produce a JSON-RPC response.
        let Some(id) = req.id else {
            continue;
        };

        let resp = handle_request(&client, id, &req.method, &req.params);
        write_response(&mut stdout, &resp);
    }
}

fn write_response<W: Write>(out: &mut W, value: &Value) {
    if let Ok(serialized) = serde_json::to_string(value) {
        let _ = writeln!(out, "{serialized}");
        let _ = out.flush();
    }
}

fn handle_request(client: &BasaltClient, id: Value, method: &str, params: &Value) -> Value {
    match method {
        "initialize" => {
            let protocol_version = params
                .get("protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or("2025-03-26");
            json_rpc_result(
                id,
                json!({
                    "protocolVersion": protocol_version,
                    "capabilities": {
                        "tools": {}
                    },
                    "serverInfo": {
                        "name": "basalt-qwen-mcp",
                        "version": "0.1.0"
                    }
                }),
            )
        }
        "ping" => json_rpc_result(id, json!({})),
        "tools/list" => json_rpc_result(id, json!({ "tools": tool_definitions() })),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            match dispatch_tool(client, name, &args) {
                Ok(text) => json_rpc_result(
                    id,
                    json!({
                        "content": [{ "type": "text", "text": text }],
                        "isError": false
                    }),
                ),
                Err(err) => json_rpc_result(
                    id,
                    json!({
                        "content": [{ "type": "text", "text": err }],
                        "isError": true
                    }),
                ),
            }
        }
        _ => json_rpc_error(id, -32601, format!("Method not found: {method}")),
    }
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "qwen_ask",
            "description": "Ask local Qwen4-35B-A3B on Basalt (reasoning enabled) to analyze, summarize, design, or answer questions. Pass file paths in input_files so the server reads them directly from disk instead of loading them into the orchestrator's context.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "prompt": {
                        "type": "string",
                        "description": "Concise instruction or question for Qwen4."
                    },
                    "input_files": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Optional list of workspace-relative or absolute file paths to read from disk and include as context."
                    },
                    "system": {
                        "type": "string",
                        "description": "Optional system prompt override."
                    },
                    "max_tokens": {
                        "type": "integer",
                        "description": "Maximum completion tokens including reasoning (default 8192)."
                    },
                    "temperature": {
                        "type": "number",
                        "description": "Sampling temperature (default 0.3)."
                    },
                    "include_reasoning": {
                        "type": "boolean",
                        "description": "Include Qwen's reasoning trace in the returned output (default false to save orchestrator tokens)."
                    }
                },
                "required": ["prompt"]
            }
        },
        {
            "name": "qwen_write_file",
            "description": "Have local Qwen4-35B-A3B (reasoning enabled) generate a complete file and write it directly to output_file inside the workspace. Returns only a compact confirmation (lines, bytes, token usage) without echoing the file contents into the orchestrator's context.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "prompt": {
                        "type": "string",
                        "description": "Detailed specification of the file to generate."
                    },
                    "output_file": {
                        "type": "string",
                        "description": "Target workspace-relative or absolute file path to write."
                    },
                    "input_files": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Optional reference file paths read directly from disk and provided to Qwen4."
                    },
                    "system": {
                        "type": "string",
                        "description": "Optional additional system instructions."
                    },
                    "max_tokens": {
                        "type": "integer",
                        "description": "Maximum completion tokens including reasoning (default 12000)."
                    },
                    "temperature": {
                        "type": "number",
                        "description": "Sampling temperature (default 0.2)."
                    }
                },
                "required": ["prompt", "output_file"]
            }
        },
        {
            "name": "qwen_edit_file",
            "description": "Have local Qwen4-35B-A3B (reasoning enabled) read target_file plus optional input_files from disk, apply the requested changes, and overwrite target_file directly. Returns only a compact summary without echoing the file contents.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "target_file": {
                        "type": "string",
                        "description": "Workspace-relative or absolute path of the existing file to modify."
                    },
                    "prompt": {
                        "type": "string",
                        "description": "Exact description of the edits or bug fixes to apply to target_file."
                    },
                    "input_files": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Optional additional reference file paths read from disk."
                    },
                    "system": {
                        "type": "string",
                        "description": "Optional additional system instructions."
                    },
                    "max_tokens": {
                        "type": "integer",
                        "description": "Maximum completion tokens including reasoning (default 12000)."
                    },
                    "temperature": {
                        "type": "number",
                        "description": "Sampling temperature (default 0.2)."
                    }
                },
                "required": ["target_file", "prompt"]
            }
        }
    ])
}

fn dispatch_tool(client: &BasaltClient, name: &str, args: &Value) -> Result<String, String> {
    match name {
        "qwen_ask" => handle_qwen_ask(client, args),
        "qwen_write_file" => handle_qwen_write_file(client, args),
        "qwen_edit_file" => handle_qwen_edit_file(client, args),
        _ => Err(format!("Unknown tool: {name}")),
    }
}

fn handle_qwen_ask(client: &BasaltClient, args: &Value) -> Result<String, String> {
    let prompt = req_str(args, "prompt")?;
    let input_files = opt_str_array(args, "input_files");
    let system = args
        .get("system")
        .and_then(Value::as_str)
        .unwrap_or("You are an expert senior software engineer assisting an orchestrator. Be accurate, thorough in reasoning, and concise in your final answer.");
    let max_tokens = args
        .get("max_tokens")
        .and_then(Value::as_u64)
        .map(|n| n as u32)
        .unwrap_or(8192);
    let temperature = args
        .get("temperature")
        .and_then(Value::as_f64)
        .map(|n| n as f32)
        .unwrap_or(0.3);
    let include_reasoning = args
        .get("include_reasoning")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let file_context = load_input_files(&client.config.workspace, &input_files)?;
    let user_content = if file_context.is_empty() {
        prompt.to_string()
    } else {
        format!("{file_context}\n\n---\nTask:\n{prompt}")
    };

    let messages = vec![
        ChatMessage {
            role: "system".into(),
            content: system.into(),
        },
        ChatMessage {
            role: "user".into(),
            content: user_content,
        },
    ];

    let result = client.complete(&messages, temperature, max_tokens)?;
    let mut out = String::new();
    if include_reasoning {
        if let Some(r) = result.reasoning.as_deref() {
            out.push_str("<reasoning>\n");
            out.push_str(r);
            out.push_str("\n</reasoning>\n\n");
        }
    }
    out.push_str(result.content.trim());
    out.push_str(&format!(
        "\n\n[basalt:{}, finish={}, {}]",
        client.config.model,
        result.finish_reason.as_deref().unwrap_or("unknown"),
        result.usage_summary
    ));
    Ok(out)
}

fn handle_qwen_write_file(client: &BasaltClient, args: &Value) -> Result<String, String> {
    let prompt = req_str(args, "prompt")?;
    let output_file = req_str(args, "output_file")?;
    let input_files = opt_str_array(args, "input_files");
    let extra_system = args.get("system").and_then(Value::as_str).unwrap_or("");
    let max_tokens = args
        .get("max_tokens")
        .and_then(Value::as_u64)
        .map(|n| n as u32)
        .unwrap_or(12000);
    let temperature = args
        .get("temperature")
        .and_then(Value::as_f64)
        .map(|n| n as f32)
        .unwrap_or(0.2);

    let target_path = resolve_workspace_write_path(&client.config.workspace, output_file)?;
    let file_context = load_input_files(&client.config.workspace, &input_files)?;

    let mut system = String::from(
        "You are an expert software engineer generating a single complete source file. \
         Think carefully before answering. In your final response, output ONLY the complete, \
         ready-to-save file contents with NO prose, NO explanations before or after, and NO diff markers.",
    );
    if !extra_system.trim().is_empty() {
        system.push_str("\n\nAdditional instructions:\n");
        system.push_str(extra_system.trim());
    }

    let user_content = if file_context.is_empty() {
        format!("Target file path: {output_file}\n\nSpecification:\n{prompt}")
    } else {
        format!("{file_context}\n\n---\nTarget file path: {output_file}\n\nSpecification:\n{prompt}")
    };

    let messages = vec![
        ChatMessage {
            role: "system".into(),
            content: system,
        },
        ChatMessage {
            role: "user".into(),
            content: user_content,
        },
    ];

    let result = client.complete(&messages, temperature, max_tokens)?;
    if result.finish_reason.as_deref() == Some("length") {
        return Err(format!(
            "Qwen4 hit max_tokens ({max_tokens}) before completing {output_file}; file was NOT written ({}). Retry with higher max_tokens or split the file.",
            result.usage_summary
        ));
    }

    let final_code = extract_file_body(&result.content);
    if final_code.trim().is_empty() {
        return Err(format!(
            "Qwen4 returned empty content for {output_file}; file was NOT written ({}).",
            result.usage_summary
        ));
    }

    if let Some(parent) = target_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("failed creating parent directory {}: {e}", parent.display()))?;
    }
    fs::write(&target_path, &final_code)
        .map_err(|e| format!("failed writing {}: {e}", target_path.display()))?;

    let line_count = final_code.lines().count();
    Ok(format!(
        "Wrote {} ({} lines, {} bytes)\n[basalt:{}, finish={}, {}]",
        target_path.display(),
        line_count,
        final_code.len(),
        client.config.model,
        result.finish_reason.as_deref().unwrap_or("unknown"),
        result.usage_summary
    ))
}

fn handle_qwen_edit_file(client: &BasaltClient, args: &Value) -> Result<String, String> {
    let target_file = req_str(args, "target_file")?;
    let prompt = req_str(args, "prompt")?;
    let input_files = opt_str_array(args, "input_files");
    let extra_system = args.get("system").and_then(Value::as_str).unwrap_or("");
    let max_tokens = args
        .get("max_tokens")
        .and_then(Value::as_u64)
        .map(|n| n as u32)
        .unwrap_or(12000);
    let temperature = args
        .get("temperature")
        .and_then(Value::as_f64)
        .map(|n| n as f32)
        .unwrap_or(0.2);

    let target_path = resolve_workspace_write_path(&client.config.workspace, target_file)?;
    let existing = fs::read_to_string(&target_path)
        .map_err(|e| format!("failed reading target_file {}: {e}", target_path.display()))?;
    let old_lines = existing.lines().count();

    let extra_context = load_input_files(&client.config.workspace, &input_files)?;

    let mut system = String::from(
        "You are an expert software engineer editing an existing source file. \
         Think carefully, preserve unrelated code and formatting, and output ONLY the complete \
         updated file contents with NO prose, NO commentary, and NO diff markers.",
    );
    if !extra_system.trim().is_empty() {
        system.push_str("\n\nAdditional instructions:\n");
        system.push_str(extra_system.trim());
    }

    let mut user_content = String::new();
    if !extra_context.is_empty() {
        user_content.push_str(&extra_context);
        user_content.push_str("\n\n");
    }
    user_content.push_str(&format!(
        "=== CURRENT FILE: {target_file} ===\n{existing}\n=== END CURRENT FILE ===\n\nRequested edits:\n{prompt}"
    ));

    let messages = vec![
        ChatMessage {
            role: "system".into(),
            content: system,
        },
        ChatMessage {
            role: "user".into(),
            content: user_content,
        },
    ];

    let result = client.complete(&messages, temperature, max_tokens)?;
    if result.finish_reason.as_deref() == Some("length") {
        return Err(format!(
            "Qwen4 hit max_tokens ({max_tokens}) while editing {target_file}; file was NOT modified ({}).",
            result.usage_summary
        ));
    }

    let updated = extract_file_body(&result.content);
    if updated.trim().is_empty() {
        return Err(format!(
            "Qwen4 returned empty content while editing {target_file}; file was NOT modified ({}).",
            result.usage_summary
        ));
    }

    fs::write(&target_path, &updated)
        .map_err(|e| format!("failed writing {}: {e}", target_path.display()))?;

    let new_lines = updated.lines().count();
    Ok(format!(
        "Updated {} ({} -> {} lines, {} bytes)\n[basalt:{}, finish={}, {}]",
        target_path.display(),
        old_lines,
        new_lines,
        updated.len(),
        client.config.model,
        result.finish_reason.as_deref().unwrap_or("unknown"),
        result.usage_summary
    ))
}

fn load_input_files(workspace: &Path, paths: &[String]) -> Result<String, String> {
    if paths.is_empty() {
        return Ok(String::new());
    }
    let mut out = String::new();
    for raw in paths {
        let resolved = resolve_read_path(workspace, raw);
        let meta = fs::metadata(&resolved)
            .map_err(|e| format!("cannot access input_file {raw} ({}): {e}", resolved.display()))?;
        if meta.len() as usize > MAX_INPUT_FILE_BYTES {
            return Err(format!(
                "input_file {raw} exceeds {} byte limit ({} bytes)",
                MAX_INPUT_FILE_BYTES,
                meta.len()
            ));
        }
        let body = fs::read_to_string(&resolved)
            .map_err(|e| format!("cannot read input_file {raw} ({}): {e}", resolved.display()))?;
        out.push_str(&format!("=== FILE: {raw} ===\n{body}\n=== END FILE: {raw} ===\n\n"));
    }
    Ok(out)
}

fn resolve_read_path(workspace: &Path, raw: &str) -> PathBuf {
    let p = Path::new(raw);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        workspace.join(p)
    }
}

/// Resolves `raw` relative to `workspace`, normalizes `..`/`.` without requiring the file
/// to exist yet, and enforces that writes stay strictly inside `workspace`.
fn resolve_workspace_write_path(workspace: &Path, raw: &str) -> Result<PathBuf, String> {
    let candidate = resolve_read_path(workspace, raw);
    let normalized = normalize_lexical(&candidate);
    let norm_ws = normalize_lexical(workspace);
    if !normalized.starts_with(&norm_ws) {
        return Err(format!(
            "refusing to write outside workspace ({}): {}",
            norm_ws.display(),
            normalized.display()
        ));
    }
    Ok(normalized)
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Prefix(p) => out.push(p.as_os_str()),
            Component::RootDir => out.push(comp.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(c) => out.push(c),
        }
    }
    out
}

/// Splits optional inline `<think>...</think>` blocks from assistant content.
fn split_inline_think(raw: &str) -> (Option<String>, String) {
    let trimmed = raw.trim_start();
    if let Some(rest) = trimmed.strip_prefix("<think>") {
        if let Some(end_idx) = rest.find("</think>") {
            let thought = rest[..end_idx].trim().to_string();
            let after = rest[end_idx + "</think>".len()..].trim_start().to_string();
            return (Some(thought), after);
        }
        // Unclosed <think> tag: treat everything as reasoning and empty final answer.
        return (Some(rest.trim().to_string()), String::new());
    }
    (None, raw.to_string())
}

/// Strips a single outer markdown code fence (e.g. ```rust\n...\n```) if present,
/// ensuring a trailing newline on non-empty files.
fn extract_file_body(raw: &str) -> String {
    let trimmed = raw.trim();
    let unwrapped = if trimmed.starts_with("```") && trimmed.ends_with("```") {
        let mut lines = trimmed.lines();
        let first = lines.next().unwrap_or("");
        let rest: Vec<&str> = lines.collect();
        if first.starts_with("```") && rest.last().map(|l| l.trim()) == Some("```") {
            rest[..rest.len() - 1].join("\n")
        } else {
            trimmed.to_string()
        }
    } else {
        trimmed.to_string()
    };

    if unwrapped.is_empty() {
        unwrapped
    } else if unwrapped.ends_with('\n') {
        unwrapped
    } else {
        format!("{unwrapped}\n")
    }
}

fn req_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("missing required string parameter '{key}'"))
}

fn opt_str_array(args: &Value, key: &str) -> Vec<String> {
    args.get(key)
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(ToString::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn env_non_empty(key: &str) -> Option<String> {
    env::var(key)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn json_rpc_result(id: Value, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result
    })
}

fn json_rpc_error(id: Value, code: i64, message: String) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {
            "code": code,
            "message": message
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_inline_think_block() {
        let (thought, body) = split_inline_think("<think>\nstep 1\nstep 2\n</think>\nfinal answer");
        assert_eq!(thought.as_deref(), Some("step 1\nstep 2"));
        assert_eq!(body, "final answer");
    }

    #[test]
    fn unwraps_outer_code_fence() {
        let fenced = "```rust\nfn main() {\n    println!(\"hi\");\n}\n```";
        assert_eq!(
            extract_file_body(fenced),
            "fn main() {\n    println!(\"hi\");\n}\n"
        );
    }

    #[test]
    fn keeps_raw_code_untouched() {
        let raw = "fn main() {}\n";
        assert_eq!(extract_file_body(raw), "fn main() {}\n");
    }

    #[test]
    fn blocks_write_outside_workspace() {
        let ws = Path::new("/home/fabio/projects/kumo");
        assert!(resolve_workspace_write_path(ws, "mobile/Cargo.toml").is_ok());
        assert!(resolve_workspace_write_path(ws, "../etc/passwd").is_err());
        assert!(resolve_workspace_write_path(ws, "/tmp/escape.txt").is_err());
    }

    #[test]
    fn handles_mcp_initialize_and_tools_list() {
        let client = BasaltClient::new(Config {
            base_url: DEFAULT_BASE_URL.into(),
            model: DEFAULT_MODEL.into(),
            api_key: None,
            workspace: PathBuf::from(DEFAULT_WORKSPACE),
            docker_container: None,
            timeout: Duration::from_secs(10),
        });
        let init = handle_request(
            &client,
            json!(1),
            "initialize",
            &json!({"protocolVersion": "2025-03-26"}),
        );
        assert_eq!(init["result"]["serverInfo"]["name"], "basalt-qwen-mcp");

        let list = handle_request(&client, json!(2), "tools/list", &json!({}));
        let tools = list["result"]["tools"].as_array().expect("tools array");
        assert_eq!(tools.len(), 3);
    }
}
