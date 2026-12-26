//! Embedded on-device GGUF LLM engine powered by `llama-cpp-2` (compiled under Cargo feature
//! `embedded-gguf`, with optional Vulkan GPU offloading via `gguf-vulkan`).
//!
//! Optimized for Gemma 4 E2B / E4B (`Q4_K_M`) on Android ARM64:
//! - Configurable GPU offload layers (`n_gpu_layers`, default 99 when Vulkan enabled)
//! - Conservative mobile context size (default 4096 tokens to respect Android RAM budgets)
//! - Clean ChatML / Gemma turn formatting + multi-round `<tool_call>` loop sharing Kumo's 6 Rust tools.

use super::agent::{AgentTurnResponse, build_system_prompt, parse_inline_tool_calls};
use super::openai_client::ChatTurnMessage;
use super::tools::execute_tool;
use crate::api::ApiClient;
use crate::context::GmailCredentials;
use crate::model::{CalendarEvent, Task, UserProfile};
use serde::{Deserialize, Serialize};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GgufConfig {
    pub model_path: String,
    pub context_size: u32,
    pub gpu_layers: u32,
    pub threads: i32,
}

impl Default for GgufConfig {
    fn default() -> Self {
        Self {
            model_path: String::new(),
            context_size: 4096,
            gpu_layers: 99,
            threads: 4,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GgufStatus {
    pub compiled_with_gguf: bool,
    pub compiled_with_vulkan: bool,
    pub loaded: bool,
    pub model_path: String,
}

/// Formats conversation messages into a clean Gemma 4 / Instruct prompt template.
pub fn format_gemma_prompt(messages: &[ChatTurnMessage]) -> String {
    let mut out = String::new();
    for m in messages {
        let body = m.content.as_deref().unwrap_or("");
        match m.role.as_str() {
            "system" => {
                out.push_str("<start_of_turn>system\n");
                out.push_str(body);
                out.push_str("<end_of_turn>\n");
            }
            "user" => {
                out.push_str("<start_of_turn>user\n");
                out.push_str(body);
                out.push_str("<end_of_turn>\n");
            }
            "assistant" => {
                out.push_str("<start_of_turn>model\n");
                out.push_str(body);
                out.push_str("<end_of_turn>\n");
            }
            "tool" => {
                let tool_name = m.name.as_deref().unwrap_or("tool");
                out.push_str("<start_of_turn>user\n<tool_response name=\"");
                out.push_str(tool_name);
                out.push_str("\">");
                out.push_str(body);
                out.push_str("</tool_response><end_of_turn>\n");
            }
            _ => {}
        }
    }
    out.push_str("<start_of_turn>model\n");
    out
}

#[cfg(feature = "embedded-gguf")]
mod real_impl {
    use super::*;
    use llama_cpp_2::context::params::LlamaContextParams;
    use llama_cpp_2::llama_backend::LlamaBackend;
    use llama_cpp_2::llama_batch::LlamaBatch;
    use llama_cpp_2::model::params::LlamaModelParams;
    use llama_cpp_2::model::LlamaModel;
    use llama_cpp_2::sampling::LlamaSampler;
    use std::num::NonZeroU32;
    use std::path::Path;

    struct LoadedModel {
        backend: LlamaBackend,
        model: LlamaModel,
        config: GgufConfig,
    }

    // SAFETY: Access is serialized through a global Mutex; llama.cpp model weights are read-only
    // once loaded and context creation/inference occurs strictly under the lock.
    unsafe impl Send for LoadedModel {}

    static ENGINE: OnceLock<Mutex<Option<LoadedModel>>> = OnceLock::new();

    fn slot() -> &'static Mutex<Option<LoadedModel>> {
        ENGINE.get_or_init(|| Mutex::new(None))
    }

    pub fn status() -> GgufStatus {
        let guard = slot().lock().unwrap_or_else(|e| e.into_inner());
        GgufStatus {
            compiled_with_gguf: true,
            compiled_with_vulkan: cfg!(feature = "gguf-vulkan"),
            loaded: guard.is_some(),
            model_path: guard
                .as_ref()
                .map(|m| m.config.model_path.clone())
                .unwrap_or_default(),
        }
    }

    pub fn load_model(cfg: GgufConfig) -> Result<GgufStatus, String> {
        if cfg.model_path.trim().is_empty() {
            return Err("GGUF model_path is empty".into());
        }
        let path = Path::new(&cfg.model_path);
        if !path.exists() {
            return Err(format!("GGUF file not found: {}", path.display()));
        }

        let mut guard = slot().lock().unwrap_or_else(|e| e.into_inner());
        *guard = None;

        let backend =
            LlamaBackend::init().map_err(|e| format!("failed initializing llama.cpp backend: {e}"))?;
        let model_params = LlamaModelParams::default().with_n_gpu_layers(cfg.gpu_layers);
        let model = LlamaModel::load_from_file(&backend, path, &model_params)
            .map_err(|e| format!("failed loading GGUF model {}: {e}", path.display()))?;

        *guard = Some(LoadedModel {
            backend,
            model,
            config: cfg.clone(),
        });

        Ok(GgufStatus {
            compiled_with_gguf: true,
            compiled_with_vulkan: cfg!(feature = "gguf-vulkan"),
            loaded: true,
            model_path: cfg.model_path,
        })
    }

    pub fn unload_model() -> GgufStatus {
        let mut guard = slot().lock().unwrap_or_else(|e| e.into_inner());
        *guard = None;
        GgufStatus {
            compiled_with_gguf: true,
            compiled_with_vulkan: cfg!(feature = "gguf-vulkan"),
            loaded: false,
            model_path: String::new(),
        }
    }

    pub fn generate_once<F>(
        prompt: &str,
        temperature: f32,
        max_tokens: u32,
        mut on_delta: F,
    ) -> Result<String, String>
    where
        F: FnMut(&str),
    {
        let guard = slot().lock().unwrap_or_else(|e| e.into_inner());
        let Some(loaded) = guard.as_ref() else {
            return Err("No GGUF model loaded. Pick or download a .gguf model in Settings.".into());
        };

        let ctx_size = NonZeroU32::new(loaded.config.context_size.max(1024));
        let threads = loaded.config.threads.max(1);
        let ctx_params = LlamaContextParams::default()
            .with_n_ctx(ctx_size)
            .with_n_threads(threads)
            .with_n_threads_batch(threads);

        let mut ctx = loaded
            .model
            .new_context(&loaded.backend, ctx_params)
            .map_err(|e| format!("failed creating llama context: {e}"))?;

        let vocab = loaded.model.vocab();
        let tokens = vocab.tokenize(prompt.as_bytes(), true, true);

        let mut batch = LlamaBatch::new(tokens.len().max(512), 1);
        let last_idx = tokens.len().saturating_sub(1) as i32;
        for (i, token) in tokens.iter().enumerate() {
            batch
                .add(*token, i as i32, &[0], (i as i32) == last_idx)
                .map_err(|e| format!("batch add error: {e}"))?;
        }
        ctx.decode(&mut batch)
            .map_err(|e| format!("prompt prefill decode failed: {e}"))?;

        let mut sampler = LlamaSampler::chain_simple([
            LlamaSampler::temp(temperature.max(0.05)),
            LlamaSampler::top_p(0.95, 1),
            LlamaSampler::dist(42),
        ]);

        let mut n_cur = batch.n_tokens();
        let max_cur = n_cur + max_tokens.min(2048) as i32;
        let mut utf8_buf: Vec<u8> = Vec::new();
        let mut generated = String::new();

        while n_cur < max_cur {
            let token = sampler.sample(&ctx, batch.n_tokens() - 1);
            sampler.accept(token);
            if vocab.is_eog(token) {
                break;
            }
            let raw_bytes = vocab.token_to_piece(token, true, None);
            utf8_buf.extend_from_slice(&raw_bytes);
            if let Ok(piece) = std::str::from_utf8(&utf8_buf) {
                let piece_owned = piece.to_string();
                utf8_buf.clear();
                if piece_owned.contains("<end_of_turn>") {
                    break;
                }
                generated.push_str(&piece_owned);
                on_delta(&piece_owned);
            }

            batch.clear();
            batch
                .add(token, n_cur, &[0], true)
                .map_err(|e| format!("decode step batch error: {e}"))?;
            n_cur += 1;
            ctx.decode(&mut batch)
                .map_err(|e| format!("token decode failed: {e}"))?;
        }

        Ok(generated)
    }
}

#[cfg(not(feature = "embedded-gguf"))]
mod real_impl {
    use super::*;

    static LAST_PATH: OnceLock<Mutex<String>> = OnceLock::new();

    pub fn status() -> GgufStatus {
        let path = LAST_PATH
            .get_or_init(|| Mutex::new(String::new()))
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        GgufStatus {
            compiled_with_gguf: false,
            compiled_with_vulkan: false,
            loaded: false,
            model_path: path,
        }
    }

    pub fn load_model(cfg: GgufConfig) -> Result<GgufStatus, String> {
        *LAST_PATH
            .get_or_init(|| Mutex::new(String::new()))
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = cfg.model_path;
        Err("kumo-core was built without the `embedded-gguf` Cargo feature. Rebuild with `--features embedded-gguf` (or `--features gguf-vulkan`) or switch LLM Mode to LiteRT-LM / Remote Basalt.".into())
    }

    pub fn unload_model() -> GgufStatus {
        status()
    }

    pub fn generate_once<F>(
        _prompt: &str,
        _temperature: f32,
        _max_tokens: u32,
        _on_delta: F,
    ) -> Result<String, String>
    where
        F: FnMut(&str),
    {
        Err("Embedded GGUF engine not enabled in this build. Use LiteRT-LM or Remote Basalt, or rebuild with `--features embedded-gguf`.".into())
    }
}

pub use real_impl::{load_model, status, unload_model};

/// Runs a multi-round Kumo tool-calling chat turn on the embedded `llama-cpp-2` GGUF model.
pub fn run_gguf_turn<F>(
    api: &ApiClient,
    user_id: u64,
    gmail: &GmailCredentials,
    profile: &UserProfile,
    history: &[ChatTurnMessage],
    existing_tasks: &[Task],
    existing_events: &[CalendarEvent],
    attached_pdfs: &[String],
    mut on_delta: F,
) -> Result<AgentTurnResponse, String>
where
    F: FnMut(&str),
{
    let sys = build_system_prompt(profile, existing_tasks, existing_events, attached_pdfs, true);
    let mut messages = Vec::with_capacity(history.len() + 1);
    messages.push(ChatTurnMessage::system(sys));
    messages.extend(history.iter().cloned());

    let mut proposals = Vec::new();
    let mut tool_trace = Vec::new();
    let mut final_reply = String::new();

    for _round in 0..4 {
        let prompt = format_gemma_prompt(&messages);
        let raw = real_impl::generate_once(&prompt, profile.temperature, profile.max_tokens, &mut on_delta)?;
        let (visible, calls) = parse_inline_tool_calls(&raw);
        messages.push(ChatTurnMessage::assistant(Some(raw), None));

        if calls.is_empty() {
            final_reply = visible;
            break;
        }

        for tc in calls {
            tool_trace.push(tc.function.name.clone());
            let outcome = execute_tool(
                &tc.function.name,
                &tc.function.arguments,
                api,
                user_id,
                gmail,
            );
            if let Some(p) = outcome.proposal {
                proposals.push(p);
            }
            messages.push(ChatTurnMessage::tool_result(
                tc.id,
                tc.function.name,
                outcome.output_json,
            ));
        }
    }

    Ok(AgentTurnResponse {
        reply: final_reply,
        proposals,
        tool_trace,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_gemma_turns_cleanly() {
        let msgs = vec![
            ChatTurnMessage::system("You are Kumo."),
            ChatTurnMessage::user("Hello!"),
        ];
        let prompt = format_gemma_prompt(&msgs);
        assert!(prompt.contains("<start_of_turn>system\nYou are Kumo.<end_of_turn>"));
        assert!(prompt.ends_with("<start_of_turn>model\n"));
    }
}
