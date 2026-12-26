//! `CalendarEvent` domain object (Android port).
//!
//! Fields:
//! - `category`: grouping label (e.g. `"Work"`, `"Health"`, `"Social"`)
//! - `start`: beginning date/time
//! - `end`: end date/time (must be `>= start`)
//! - `priority`: importance level in `1..=3`

use chrono::{DateTime, FixedOffset};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::time::Duration;

use super::rating::{EventPriority, OutOfRangeError};

/// Visual tone used by the UI layer to colour an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EventTone {
    Sky,
    Deep,
    Mint,
}

/// Errors produced while building or mutating a [`CalendarEvent`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EventError {
    EmptyTitle,
    InvalidPriority(OutOfRangeError),
    EndBeforeStart,
}

impl fmt::Display for EventError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTitle => write!(f, "event title must not be empty"),
            Self::InvalidPriority(err) => write!(f, "invalid event priority: {err}"),
            Self::EndBeforeStart => write!(f, "event end date must not be before start date"),
        }
    }
}

impl std::error::Error for EventError {}

/// Backwards-compatible alias.
pub type CalendarEventError = EventError;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CalendarEvent {
    pub id: u64,
    #[serde(default)]
    pub user_id: u64,
    pub title: String,
    pub category: String,
    pub start: DateTime<FixedOffset>,
    pub end: DateTime<FixedOffset>,
    pub priority: EventPriority,
}

impl CalendarEvent {
    pub fn new(
        id: u64,
        title: impl Into<String>,
        category: impl Into<String>,
        start: DateTime<FixedOffset>,
        end: DateTime<FixedOffset>,
        priority: u8,
    ) -> Result<Self, EventError> {
        Self::for_user(id, 0, title, category, start, end, priority)
    }

    pub fn for_user(
        id: u64,
        user_id: u64,
        title: impl Into<String>,
        category: impl Into<String>,
        start: DateTime<FixedOffset>,
        end: DateTime<FixedOffset>,
        priority: u8,
    ) -> Result<Self, EventError> {
        let title = title.into();
        if title.trim().is_empty() {
            return Err(EventError::EmptyTitle);
        }
        if end < start {
            return Err(EventError::EndBeforeStart);
        }
        let priority = EventPriority::new(priority).map_err(EventError::InvalidPriority)?;
        Ok(Self {
            id,
            user_id,
            title,
            category: category.into(),
            start,
            end,
            priority,
        })
    }

    // --- getters -------------------------------------------------------

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn user_id(&self) -> u64 {
        self.user_id
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn category(&self) -> &str {
        &self.category
    }

    pub fn start(&self) -> DateTime<FixedOffset> {
        self.start
    }

    pub fn end(&self) -> DateTime<FixedOffset> {
        self.end
    }

    pub fn priority(&self) -> EventPriority {
        self.priority
    }

    // --- setters -------------------------------------------------------

    pub fn set_title(&mut self, title: impl Into<String>) -> Result<(), EventError> {
        let title = title.into();
        if title.trim().is_empty() {
            return Err(EventError::EmptyTitle);
        }
        self.title = title;
        Ok(())
    }

    pub fn set_category(&mut self, category: impl Into<String>) {
        self.category = category.into();
    }

    pub fn set_user_id(&mut self, user_id: u64) {
        self.user_id = user_id;
    }

    pub fn set_start(&mut self, start: DateTime<FixedOffset>) -> Result<(), EventError> {
        if self.end < start {
            return Err(EventError::EndBeforeStart);
        }
        self.start = start;
        Ok(())
    }

    pub fn set_end(&mut self, end: DateTime<FixedOffset>) -> Result<(), EventError> {
        if end < self.start {
            return Err(EventError::EndBeforeStart);
        }
        self.end = end;
        Ok(())
    }

    pub fn set_priority(&mut self, priority: u8) -> Result<(), EventError> {
        self.priority = EventPriority::new(priority).map_err(EventError::InvalidPriority)?;
        Ok(())
    }

    // --- derived values ------------------------------------------------

    #[allow(dead_code)]
    pub fn duration(&self) -> Duration {
        let secs = (self.end - self.start).num_seconds().max(0) as u64;
        Duration::from_secs(secs)
    }

    pub fn tone(&self) -> EventTone {
        match self.priority.get() {
            3 => EventTone::Deep,
            2 => EventTone::Sky,
            _ => EventTone::Mint,
        }
    }

    pub fn time_range_label(&self) -> String {
        let start_hm = self.start.format("%H:%M").to_string();
        let end_hm = self.end.format("%H:%M").to_string();
        format!("{start_hm} – {end_hm}")
    }

    pub fn summary_meta(&self) -> String {
        let day = self.start.format("%a %b %-d").to_string();
        format!(
            "{} · {day} · {} · P{}",
            self.category,
            self.time_range_label(),
            self.priority
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn dt(day: u32, hour: u32, min: u32) -> DateTime<FixedOffset> {
        chrono::Utc
            .with_ymd_and_hms(2026, 12, day, hour, min, 0)
            .single()
            .expect("valid date")
            .fixed_offset()
    }

    #[test]
    fn validates_title_dates_and_priority() {
        let start = dt(24, 14, 0);
        let end = dt(24, 15, 30);

        let event = CalendarEvent::new(1, "Design review", "Work", start, end, 2)
            .expect("valid event");
        assert_eq!(event.category(), "Work");
        assert_eq!(event.priority().get(), 2);
        assert_eq!(event.duration(), Duration::from_secs(5400));

        assert!(CalendarEvent::new(2, "   ", "Work", start, end, 2).is_err());
        assert!(CalendarEvent::new(3, "Bad low", "Work", start, end, 0).is_err());
        assert!(CalendarEvent::new(4, "Bad high", "Work", start, end, 4).is_err());
        assert!(CalendarEvent::new(5, "Reversed", "Work", end, start, 2).is_err());
    }

    #[test]
    fn maps_priority_to_tone() {
        let start = dt(1, 9, 0);
        let end = dt(1, 10, 0);
        let mut event = CalendarEvent::new(1, "Standup", "Work", start, end, 1).unwrap();
        assert_eq!(event.tone(), EventTone::Mint);
        event.set_priority(2).unwrap();
        assert_eq!(event.tone(), EventTone::Sky);
        event.set_priority(3).unwrap();
        assert_eq!(event.tone(), EventTone::Deep);
        assert!(event.set_priority(9).is_err());
    }

    #[test]
    fn setters_reject_invalid_state() {
        let start = dt(2, 8, 0);
        let end = dt(2, 9, 0);
        let mut event = CalendarEvent::new(1, "Gym", "Health", start, end, 1).unwrap();

        assert!(event.set_title("  ").is_err());
        assert!(event.set_end(dt(2, 7, 0)).is_err());
        assert!(event.set_start(dt(2, 10, 0)).is_err());

        event.set_title("Morning gym").unwrap();
        event.set_category("Wellness");
        event.set_user_id(42);
        assert_eq!(event.title(), "Morning gym");
        assert_eq!(event.category(), "Wellness");
        assert_eq!(event.user_id(), 42);
        assert_eq!(event.time_range_label(), "08:00 – 09:00");
    }

    #[test]
    fn serde_roundtrip() {
        let event =
            CalendarEvent::new(7, "Release", "Work", dt(24, 14, 0), dt(24, 15, 30), 3).unwrap();
        let json = serde_json::to_string(&event).expect("serialize");
        let back: CalendarEvent = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, event);
        assert_eq!(serde_json::to_string(&event.tone()).unwrap(), "\"deep\"");
    }
}
