//! Gmail REST API v1 context source producing the exact same `ContextItem`
//! JSON structure as `BeeperSource`.
//!
//! Authentication (either option works):
//! 1. Direct OAuth2 access token:
//!    - `KUMO_GMAIL_ACCESS_TOKEN`
//! 2. Automatic OAuth2 token refresh (recommended for long-lived sessions):
//!    - `KUMO_GMAIL_CLIENT_ID`
//!    - `KUMO_GMAIL_CLIENT_SECRET`
//!    - `KUMO_GMAIL_REFRESH_TOKEN`

use base64::Engine;
use base64::engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD};
use gtk::glib;
use serde::Deserialize;
use serde_json::Value;
use std::time::Duration;

use crate::context::{ContextItem, ContextSource, ContextSourceKind};
use crate::local_config::LocalConfig;
use crate::model::time;

const GMAIL_API_BASE: &str = "https://gmail.googleapis.com/gmail/v1/users/me";
const OAUTH_TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const MAX_EMAILS: usize = 25;

pub struct GmailSource {
    access_token: Option<String>,
    client_id: Option<String>,
    client_secret: Option<String>,
    refresh_token: Option<String>,
    agent: ureq::Agent,
}

#[derive(Deserialize)]
struct OAuthTokenResponse {
    access_token: String,
}

impl GmailSource {
    pub fn from_env() -> Self {
        let cfg = LocalConfig::load();
        let env_opt = |k: &str| {
            std::env::var(k)
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        };
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(10)))
            .http_status_as_error(false)
            .build()
            .into();

        Self {
            access_token: cfg.resolved_gmail_token(),
            client_id: env_opt("KUMO_GMAIL_CLIENT_ID"),
            client_secret: env_opt("KUMO_GMAIL_CLIENT_SECRET"),
            refresh_token: env_opt("KUMO_GMAIL_REFRESH_TOKEN"),
            agent,
        }
    }

    fn resolve_access_token(&self) -> Result<String, String> {
        if let (Some(cid), Some(csec), Some(rtok)) = (
            self.client_id.as_deref(),
            self.client_secret.as_deref(),
            self.refresh_token.as_deref(),
        ) {
            let mut resp = self
                .agent
                .post(OAUTH_TOKEN_URL)
                .send_form([
                    ("client_id", cid),
                    ("client_secret", csec),
                    ("refresh_token", rtok),
                    ("grant_type", "refresh_token"),
                ])
                .map_err(|e| format!("gmail oauth refresh failed: {e}"))?;
            let status = resp.status().as_u16();
            if !(200..300).contains(&status) {
                let body = resp.body_mut().read_to_string().unwrap_or_default();
                return Err(format!("gmail oauth HTTP {status}: {body}"));
            }
            let parsed: OAuthTokenResponse = resp
                .body_mut()
                .read_json()
                .map_err(|e| format!("decode gmail oauth token: {e}"))?;
            return Ok(parsed.access_token);
        }

        self.access_token
            .clone()
            .ok_or_else(|| "Gmail credentials not configured".to_string())
    }

    fn get_gmail_json(&self, url: &str, token: &str) -> Result<Value, String> {
        let mut resp = self
            .agent
            .get(url)
            .header("Authorization", &format!("Bearer {token}"))
            .call()
            .map_err(|e| format!("gmail request failed: {e}"))?;
        let status = resp.status().as_u16();
        if !(200..300).contains(&status) {
            let body = resp.body_mut().read_to_string().unwrap_or_default();
            return Err(format!("gmail HTTP {status}: {body}"));
        }
        resp.body_mut()
            .read_json::<Value>()
            .map_err(|e| format!("decode gmail JSON: {e}"))
    }
}

impl ContextSource for GmailSource {
    fn name(&self) -> &'static str {
        "Gmail"
    }

    fn is_configured(&self) -> bool {
        self.access_token.is_some()
            || (self.client_id.is_some()
                && self.client_secret.is_some()
                && self.refresh_token.is_some())
    }

    fn fetch_since(&self, since_unix: i64) -> Result<Vec<ContextItem>, String> {
        if !self.is_configured() {
            return Ok(Vec::new());
        }
        let token = self.resolve_access_token()?;
        let now_unix = glib::DateTime::now_utc()
            .map(|d| d.to_unix())
            .unwrap_or(since_unix);
        let lookback_days = ((now_unix - since_unix + 86_399) / 86_400).clamp(1, 30);
        let list_url = format!(
            "{GMAIL_API_BASE}/messages?q=newer_than:{lookback_days}d&maxResults={MAX_EMAILS}"
        );
        let list_json = self.get_gmail_json(&list_url, &token)?;
        let Some(messages) = list_json.get("messages").and_then(Value::as_array) else {
            return Ok(Vec::new());
        };

        let mut items = Vec::new();
        for entry in messages.iter().take(MAX_EMAILS) {
            let Some(id) = entry.get("id").and_then(Value::as_str) else {
                continue;
            };
            let detail_url = format!("{GMAIL_API_BASE}/messages/{id}?format=full");
            let Ok(detail) = self.get_gmail_json(&detail_url, &token) else {
                continue;
            };
            if let Some(item) = parse_gmail_message(&detail, since_unix) {
                items.push(item);
            }
        }

        Ok(items)
    }
}

/// Parses a Gmail API `messages.get(format=full)` JSON payload into a unified `ContextItem`.
pub fn parse_gmail_message(msg: &Value, since_unix: i64) -> Option<ContextItem> {
    let id = msg.get("id").and_then(Value::as_str)?;
    let internal_ms: i64 = msg
        .get("internalDate")
        .and_then(Value::as_str)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let unix_secs = internal_ms / 1000;
    if unix_secs > 0 && unix_secs < since_unix {
        return None;
    }

    let dt = if unix_secs > 0 {
        glib::DateTime::from_unix_utc(unix_secs).ok()?
    } else {
        glib::DateTime::now_utc().ok()?
    };

    let payload = msg.get("payload");
    let headers = payload
        .and_then(|p| p.get("headers"))
        .and_then(Value::as_array);
    let from = find_header(headers, "From").unwrap_or("Unknown sender");
    let subject = find_header(headers, "Subject").map(String::from);

    let body_text = payload
        .and_then(extract_payload_text)
        .or_else(|| msg.get("snippet").and_then(Value::as_str).map(String::from))
        .unwrap_or_default();
    let trimmed = body_text.trim();
    if trimmed.is_empty() && subject.is_none() {
        return None;
    }

    Some(ContextItem {
        id: format!("gmail:{id}"),
        source: ContextSourceKind::Gmail,
        channel: "Gmail".into(),
        sender: from.to_string(),
        timestamp: time::to_rfc3339(&dt),
        subject,
        body: truncate_chars(trimmed, 800),
        metadata: None,
    })
}

fn find_header<'a>(headers: Option<&'a Vec<Value>>, name: &str) -> Option<&'a str> {
    headers?.iter().find_map(|h| {
        let key = h.get("name").and_then(Value::as_str)?;
        if key.eq_ignore_ascii_case(name) {
            h.get("value").and_then(Value::as_str)
        } else {
            None
        }
    })
}

fn extract_payload_text(payload: &Value) -> Option<String> {
    let mime = payload
        .get("mimeType")
        .and_then(Value::as_str)
        .unwrap_or("");
    if mime.eq_ignore_ascii_case("text/plain") {
        if let Some(data) = payload
            .get("body")
            .and_then(|b| b.get("data"))
            .and_then(Value::as_str)
        {
            if let Some(decoded) = decode_base64url(data) {
                if !decoded.trim().is_empty() {
                    return Some(decoded);
                }
            }
        }
    }

    if let Some(parts) = payload.get("parts").and_then(Value::as_array) {
        // First pass: prefer text/plain
        for part in parts {
            if let Some(text) = extract_payload_text(part) {
                return Some(text);
            }
        }
        // Second pass: fall back to stripped text/html
        for part in parts {
            let p_mime = part.get("mimeType").and_then(Value::as_str).unwrap_or("");
            if p_mime.eq_ignore_ascii_case("text/html") {
                if let Some(data) = part
                    .get("body")
                    .and_then(|b| b.get("data"))
                    .and_then(Value::as_str)
                {
                    if let Some(html) = decode_base64url(data) {
                        let stripped = strip_html_tags(&html);
                        if !stripped.trim().is_empty() {
                            return Some(stripped);
                        }
                    }
                }
            }
        }
    }

    if mime.eq_ignore_ascii_case("text/html") {
        if let Some(data) = payload
            .get("body")
            .and_then(|b| b.get("data"))
            .and_then(Value::as_str)
        {
            if let Some(html) = decode_base64url(data) {
                return Some(strip_html_tags(&html));
            }
        }
    }

    None
}

fn decode_base64url(data: &str) -> Option<String> {
    let bytes = URL_SAFE_NO_PAD
        .decode(data)
        .or_else(|_| URL_SAFE.decode(data))
        .ok()?;
    String::from_utf8(bytes).ok()
}

fn strip_html_tags(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    for ch in html.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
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
    fn parses_gmail_full_message_into_context_item() {
        let encoded_body = URL_SAFE_NO_PAD.encode("Reminder: Final report due Dec 29 at 18:00 (estimated 3 hours).");
        let ts_ms = time::from_rfc3339("2026-12-24T12:00:00Z").unwrap().to_unix() * 1000;
        let msg = json!({
            "id": "gm_99",
            "internalDate": ts_ms.to_string(),
            "payload": {
                "mimeType": "multipart/alternative",
                "headers": [
                    { "name": "From", "value": "Prof. Lee <lee@uni.edu>" },
                    { "name": "Subject", "value": "Final Report Deadline" }
                ],
                "parts": [
                    {
                        "mimeType": "text/plain",
                        "body": { "data": encoded_body }
                    }
                ]
            }
        });

        let since = time::from_rfc3339("2026-12-01T00:00:00Z").unwrap().to_unix();
        let item = parse_gmail_message(&msg, since).expect("parsed gmail");
        assert_eq!(item.id, "gmail:gm_99");
        assert_eq!(item.source, ContextSourceKind::Gmail);
        assert_eq!(item.channel, "Gmail");
        assert_eq!(item.sender, "Prof. Lee <lee@uni.edu>");
        assert_eq!(item.subject.as_deref(), Some("Final Report Deadline"));
        assert!(item.body.contains("Final report due Dec 29"));
    }
}
