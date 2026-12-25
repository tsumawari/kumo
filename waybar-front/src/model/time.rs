//! Shared RFC 3339 / ISO 8601 helpers for `glib::DateTime` <-> backend JSON.

use gtk::glib;

/// Formats a `glib::DateTime` as a strict RFC 3339 string (`YYYY-MM-DDTHH:MM:SS±HH:MM`)
/// accepted by Go's `time.Time` / `time.RFC3339`.
pub fn to_rfc3339(dt: &glib::DateTime) -> String {
    dt.format("%Y-%m-%dT%H:%M:%S%:z")
        .or_else(|_| dt.format_iso8601())
        .map(|s| s.to_string())
        .unwrap_or_default()
}

/// Parses an RFC 3339 / ISO 8601 timestamp from the backend into local time.
pub fn from_rfc3339(raw: &str) -> Result<glib::DateTime, String> {
    let parsed = glib::DateTime::from_iso8601(raw, None)
        .map_err(|e| format!("invalid timestamp '{raw}': {e}"))?;
    Ok(parsed.to_local().unwrap_or(parsed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_rfc3339() {
        let dt = from_rfc3339("2026-12-25T18:30:00Z").expect("parse RFC3339");
        let encoded = to_rfc3339(&dt);
        let decoded = from_rfc3339(&encoded).expect("re-parse RFC3339");
        assert_eq!(dt.to_unix(), decoded.to_unix());
    }
}
