pub mod agent;
pub mod gguf_engine;
pub mod openai_client;
pub mod tool_schemas;
pub mod tools;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MobileLlmBackend {
    /// Google AI Edge LiteRT-LM (Kotlin Android SDK, peak speed for Gemma 4 E2B / E4B `.litertlm`)
    LiteRtLm,
    /// Embedded Rust `llama-cpp-2` (`.gguf` Q4_K_M with Vulkan GPU / ARM KleidiAI CPU)
    EmbeddedGguf,
    /// Remote OpenAI-compatible / Basalt server over LAN, Tailscale, or WireGuard
    RemoteOpenAi,
}

impl Default for MobileLlmBackend {
    fn default() -> Self {
        Self::LiteRtLm
    }
}
