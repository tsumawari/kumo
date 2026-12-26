//! Unified context items & Gmail REST API v1 scanner for Kumo Mobile.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ContextItem {
    pub source: String,
    pub from: String,
    pub subject: String,
    pub timestamp: String,
    pub snippet: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ContextSnapshot {
    pub generated_at: String,
    pub past_days: i32,
    pub future_days: i32,
    pub items: Vec<ContextItem>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct GmailCredentials {
    pub access_token: String,
    pub refresh_token: String,
    pub client_id: String,
    pub client_secret: String,
}

impl GmailCredentials {
    pub fn is_configured(&self) -> bool {
        !self.access_token.trim().is_empty()
            || (!self.refresh_token.trim().is_empty()
                && !self.client_id.trim().is_empty()
                && !self.client_secret.trim().is_empty())
    }
}

pub fn scan_gmail(creds: &GmailCredentials, past_days: i32) -> Result<Vec<ContextItem>, String> {
    if !creds.is_configured() {
        return Err("Gmail is not configured in Settings".into());
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .http_status_as_error(false)
        .build()
        .into();

    let token = if !creds.access_token.trim().is_empty() {
        creds.access_token.trim().to_string()
    } else {
        refresh_gmail_token(&agent, creds)?
    };

    let days = past_days.clamp(1, 30);
    let list_url = format!(
        "https://gmail.googleapis.com/gmail/v1/users/me/messages?q=newer_than:{days}d&maxResults=15"
    );
    let mut resp = agent
        .get(&list_url)
        .header("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(|e| format!("Gmail list failed: {e}"))?;
    let status = resp.status().as_u16();
    if !(200..300).contains(&status) {
        let body = resp.body_mut().read_to_string().unwrap_or_default();
        return Err(format!("Gmail HTTP {status}: {body}"));
    }
    let list_json: Value = resp
        .body_mut()
        .read_json()
        .map_err(|e| format!("Gmail list JSON: {e}"))?;

    let mut out = Vec::new();
    let Some(msgs) = list_json.get("messages").and_then(Value::as_array) else {
        return Ok(out);
    };
    for m in msgs.iter().take(15) {
        let Some(id) = m.get("id").and_then(Value::as_str) else {
            continue;
        };
        let msg_url = format!(
            "https://gmail.googleapis.com/gmail/v1/users/me/messages/{id}?format=metadata&metadataHeaders=From&metadataHeaders=Subject&metadataHeaders=Date"
        );
        let Ok(mut r) = agent
            .get(&msg_url)
            .header("Authorization", &format!("Bearer {token}"))
            .call()
        else {
            continue;
        };
        if !(200..300).contains(&r.status().as_u16()) {
            continue;
        }
        let Ok(mj) = r.body_mut().read_json::<Value>() else {
            continue;
        };
        let mut from = String::new();
        let mut subject = String::new();
        let mut date = String::new();
        if let Some(headers) = mj
            .pointer("/payload/headers")
            .and_then(Value::as_array)
        {
            for h in headers {
                let name = h.get("name").and_then(Value::as_str).unwrap_or("");
                let val = h.get("value").and_then(Value::as_str).unwrap_or("");
                match name.to_ascii_lowercase().as_str() {
                    "from" => from = val.to_string(),
                    "subject" => subject = val.to_string(),
                    "date" => date = val.to_string(),
                    _ => {}
                }
            }
        }
        let snippet = mj
            .get("snippet")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        out.push(ContextItem {
            source: "gmail".into(),
            from,
            subject,
            timestamp: date,
            snippet,
        });
    }
    Ok(out)
}

fn refresh_gmail_token(agent: &ureq::Agent, creds: &GmailCredentials) -> Result<String, String> {
    let form = [
        ("client_id", creds.client_id.trim()),
        ("client_secret", creds.client_secret.trim()),
        ("refresh_token", creds.refresh_token.trim()),
        ("grant_type", "refresh_token"),
    ];
    let mut resp = agent
        .post("https://oauth2.googleapis.com/token")
        .send_form(form)
        .map_err(|e| format!("Gmail OAuth refresh failed: {e}"))?;
    let status = resp.status().as_u16();
    if !(200..300).contains(&status) {
        let body = resp.body_mut().read_to_string().unwrap_or_default();
        return Err(format!("Gmail OAuth HTTP {status}: {body}"));
    }
    let v: Value = resp
        .body_mut()
        .read_json()
        .map_err(|e| format!("Gmail OAuth JSON: {e}"))?;
    v.get("access_token")
        .and_then(Value::as_str)
        .map(ToString::to_string)
        .ok_or_else(|| "Gmail OAuth response missing access_token".into())
}
