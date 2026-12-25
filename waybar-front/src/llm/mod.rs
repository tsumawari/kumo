//! Frontend LLM agent for Kumo backed by Basalt (`gemma4-26b`, OpenAI-compatible API).

pub mod agent;
pub mod client;
pub mod tools;

pub use agent::{KumoAgent, StreamEvent};
pub use client::ChatTurnMessage;
