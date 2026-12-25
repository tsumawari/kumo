//! Plain `KEY=value` secrets loader (`~/.config/kumo/secrets`).
//!
//! Loaded once at single-threaded startup in `main.rs` before GTK or worker
//! threads start, populating any environment variable not already set so
//! Waybar-launched instances pick up Beeper, Gmail, and LLM credentials cleanly.

use std::fs;
use std::path::{Path, PathBuf};

pub fn default_path() -> PathBuf {
    if let Ok(custom) = std::env::var("KUMO_SECRETS_FILE") {
        if !custom.trim().is_empty() {
            return PathBuf::from(custom);
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home)
        .join(".config")
        .join("kumo")
        .join("secrets")
}

/// Loads `KEY=value` pairs from `~/.config/kumo/secrets` (if present) into the
/// process environment without overwriting already-set environment variables.
///
/// # Safety
/// Must only be called during single-threaded process startup before spawning
/// any threads or initializing GTK.
pub unsafe fn load_into_env() {
    let path = default_path();
    let Ok(contents) = fs::read_to_string(&path) else {
        return;
    };
    for (key, value) in parse_entries(&contents) {
        if std::env::var_os(&key).is_none() {
            // SAFETY: caller guarantees single-threaded startup before any threads exist.
            unsafe {
                std::env::set_var(&key, &value);
            }
        }
    }
}

/// Parses `KEY=value` lines (supporting `#` comments, blank lines, optional
/// leading `export `, and optional matching single/double quotes). Empty values
/// are skipped so unfilled template lines stay unset.
pub fn parse_entries(contents: &str) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    for raw_line in contents.lines() {
        let mut line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("export ") {
            line = rest.trim_start();
        }
        let Some((raw_key, raw_val)) = line.split_once('=') else {
            continue;
        };
        let key = raw_key.trim();
        if key.is_empty()
            || !key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            continue;
        }
        let val = unquote(raw_val.trim());
        if val.is_empty() {
            continue;
        }
        pairs.push((key.to_string(), val));
    }
    pairs
}

fn unquote(val: &str) -> String {
    if val.len() >= 2 {
        let bytes = val.as_bytes();
        let first = bytes[0];
        let last = bytes[val.len() - 1];
        if (first == b'"' && last == b'"') || (first == b'\'' && last == b'\'') {
            return val[1..val.len() - 1].to_string();
        }
    }
    val.to_string()
}

#[allow(dead_code)]
pub fn exists_at(path: &Path) -> bool {
    path.is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_quoted_and_export_lines() {
        let raw = r#"
            # Comment line
            KUMO_BEEPER_TOKEN=abc-123
            export KUMO_GMAIL_CLIENT_ID="my-client.apps.googleusercontent.com"
            KUMO_GMAIL_CLIENT_SECRET='GOCSPX-secret=with=equals'
            KUMO_GMAIL_REFRESH_TOKEN=
            INVALID KEY=nope
        "#;

        let parsed = parse_entries(raw);
        assert_eq!(
            parsed,
            vec![
                ("KUMO_BEEPER_TOKEN".into(), "abc-123".into()),
                (
                    "KUMO_GMAIL_CLIENT_ID".into(),
                    "my-client.apps.googleusercontent.com".into()
                ),
                (
                    "KUMO_GMAIL_CLIENT_SECRET".into(),
                    "GOCSPX-secret=with=equals".into()
                ),
            ]
        );
    }
}
