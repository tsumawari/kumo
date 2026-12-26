//! Beeper Desktop local REST API context source (`http://127.0.0.1:23373`).
//!
//! Configuration:
//! - `KUMO_BEEPER_URL`: optional base URL (default `http://127.0.0.1:23373`)
//! - `KUMO_BEEPER_TOKEN`: Bearer token from Beeper Desktop -> Settings -> Developers
//! - `KUMO_BEEPER_TOKEN_FILE`: optional path to token file (default `~/.config/beeper-token`)

use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use crate::context::{ContextItem, ContextSource, ContextSourceKind};
use crate::local_config::LocalConfig;
use crate::model::time;

const DEFAULT_BEEPER_URL: &str = "http://127.0.0.1:23373";
const MAX_CHATS: usize = 15;
const MAX_MESSAGES_PER_CHAT: usize = 10;
const MAX_TOTAL_MESSAGES: usize = 40;

pub struct BeeperSource {
    base_url: String,
    token: Option<String>,
    agent: ureq::Agent,
}

impl BeeperSource {
    pub fn from_env() -> Self {
        let cfg = LocalConfig::load();
        let base_url = if !cfg.beeper_url.trim().is_empty() {
            cfg.beeper_url.trim().trim_end_matches('/').to_string()
        } else {
            std::env::var("KUMO_BEEPER_URL")
                .ok()
                .filter(|v| !v.trim().is_empty())
                .unwrap_or_else(|| DEFAULT_BEEPER_URL.to_string())
                .trim_end_matches('/')
                .to_string()
        };

        let token = cfg.resolved_beeper_token().or_else(load_token);
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(6)))
            .http_status_as_error(false)
            .build()
            .into();

        Self {
            base_url,
            token,
            agent,
        }
    }

    fn get_json(&self, path: &str, token: &str) -> Result<Value, String> {
        let url = format!("{}{}", self.base_url, path);
        let mut resp = self
            .agent
            .get(&url)
            .header("Authorization", &format!("Bearer {token}"))
            .call()
            .map_err(|e| format!("beeper unreachable: {e}"))?;
        let status = resp.status().as_u16();
        if !(200..300).contains(&status) {
            let body = resp.body_mut().read_to_string().unwrap_or_default();
            return Err(format!("HTTP {status}: {body}"));
        }
        resp.body_mut()
            .read_json::<Value>()
            .map_err(|e| format!("decode beeper JSON: {e}"))
    }
}

impl ContextSource for BeeperSource {
    fn name(&self) -> &'static str {
        "Beeper"
    }

    fn is_configured(&self) -> bool {
        self.token.as_ref().is_some_and(|t| !t.trim().is_empty())
    }

    fn fetch_since(&self, since_unix: i64) -> Result<Vec<ContextItem>, String> {
        let Some(token) = self.token.as_deref() else {
            return Ok(Vec::new());
        };

        // 1. Fetch recent chats via Beeper Desktop local API.
        let chats_val = self.get_json(&format!("/v1/chats/search?limit={MAX_CHATS}"), token)?;
        let chats = extract_items_array(&chats_val);

        let mut results = Vec::new();
        for chat in chats.iter().take(MAX_CHATS) {
            let Some(chat_id) = first_str(chat, &["id", "chatID", "chat_id"]) else {
                continue;
            };
            let chat_title = first_str(chat, &["title", "name", "displayName"])
                .unwrap_or("Direct Message");
            let network = first_str(chat, &["network", "accountID", "service"])
                .unwrap_or("Beeper");
            let channel = format!("{network} · {chat_title}");

            let encoded_id = percent_encode_segment(chat_id);
            let msgs_path = format!("/v1/chats/{encoded_id}/messages?limit={MAX_MESSAGES_PER_CHAT}");
            let Ok(msgs_val) = self.get_json(&msgs_path, token) else {
                continue;
            };

            for msg in extract_items_array(&msgs_val) {
                if let Some(item) = parse_beeper_message(msg, &channel, since_unix) {
                    results.push(item);
                    if results.len() >= MAX_TOTAL_MESSAGES {
                        return Ok(results);
                    }
                }
            }
        }

        Ok(results)
    }
}

/// Parses a single Beeper Desktop message JSON object into a unified `ContextItem`,
/// skipping empty messages or messages older than `since_unix`.
pub fn parse_beeper_message(msg: &Value, channel: &str, since_unix: i64) -> Option<ContextItem> {
    let body = first_str(msg, &["text", "body", "content"])?.trim().to_string();
    if body.is_empty() {
        return None;
    }

    let ts_raw = first_str(msg, &["timestamp", "sentAt", "createdAt", "date"])?;
    let dt = time::from_rfc3339(ts_raw).ok()?;
    if dt.to_unix() < since_unix {
        return None;
    }

    let id = first_str(msg, &["id", "messageID", "eventID"]).unwrap_or(ts_raw);
    let sender = first_str(msg, &["senderName", "sender", "senderID"]).unwrap_or("Unknown");

    Some(ContextItem {
        id: format!("beeper:{id}"),
        source: ContextSourceKind::Beeper,
        channel: channel.to_string(),
        sender: sender.to_string(),
        timestamp: time::to_rfc3339(&dt),
        subject: None,
        body: truncate_chars(&body, 600),
        metadata: None,
    })
}

fn load_token() -> Option<String> {
    if let Ok(tok) = std::env::var("KUMO_BEEPER_TOKEN") {
        let trimmed = tok.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    let path = std::env::var("KUMO_BEEPER_TOKEN_FILE")
        .ok()
        .filter(|p| !p.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
            PathBuf::from(home).join(".config").join("beeper-token")
        });
    fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn extract_items_array(val: &Value) -> &[Value] {
    if let Some(arr) = val.as_array() {
        return arr;
    }
    for key in ["items", "messages", "chats", "results", "data"] {
        if let Some(arr) = val.get(key).and_then(Value::as_array) {
            return arr;
        }
    }
    &[]
}

fn first_str<'a>(val: &'a Value, keys: &[&str]) -> Option<&'a str> {
    keys.iter()
        .find_map(|k| val.get(*k).and_then(Value::as_str))
}

fn percent_encode_segment(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(max_chars).collect();
        t.push('…');
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_beeper_message_within_window() {
        let msg = json!({
            "id": "m42",
            "senderName": "Alex",
            "timestamp": "2026-12-24T15:00:00Z",
            "text": "Let's meet Friday at 3pm for 1 hour"
        });
        let since = time::from_rfc3339("2026-12-01T00:00:00Z").unwrap().to_unix();
        let item = parse_beeper_message(&msg, "WhatsApp · Alex", since).expect("parsed");
        assert_eq!(item.id, "beeper:m42");
        assert_eq!(item.source, ContextSourceKind::Beeper);
        assert_eq!(item.sender, "Alex");
        assert_eq!(item.channel, "WhatsApp · Alex");
        assert!(item.body.contains("Friday at 3pm"));

        // Older than window -> filtered out
        let newer_since = time::from_rfc3339("2026-12-24T16:00:00Z").unwrap().to_unix();
        assert!(parse_beeper_message(&msg, "WhatsApp · Alex", newer_since).is_none());
    }
}
