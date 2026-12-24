//! `CalendarEvent` domain object.
//!
//! Fields:
//! - `category`: grouping label (e.g. `"Work"`, `"Health"`, `"Social"`)
//! - `start`: beginning date/time
//! - `end`: end date/time (must be `>= start`)
//! - `priority`: importance level in `1..=3`

use gtk::glib;
use std::fmt;
use std::time::Duration;

use crate::model::EventTone;
use crate::model::rating::{EventPriority, OutOfRangeError};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CalendarEventError {
    InvalidPriority(OutOfRangeError),
    EndBeforeStart,
}

impl fmt::Display for CalendarEventError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPriority(err) => write!(f, "invalid event priority: {err}"),
            Self::EndBeforeStart => write!(f, "event end date must not be before start date"),
        }
    }
}

impl std::error::Error for CalendarEventError {}

#[derive(Clone, Debug)]
pub struct CalendarEvent {
    pub id: u64,
    #[allow(dead_code)]
    pub user_id: u64,
    pub title: String,
    pub category: String,
    pub start: glib::DateTime,
    pub end: glib::DateTime,
    pub priority: EventPriority,
}

impl CalendarEvent {
    pub fn new(
        id: u64,
        title: impl Into<String>,
        category: impl Into<String>,
        start: glib::DateTime,
        end: glib::DateTime,
        priority: u8,
    ) -> Result<Self, CalendarEventError> {
        Self::for_user(id, 0, title, category, start, end, priority)
    }

    pub fn for_user(
        id: u64,
        user_id: u64,
        title: impl Into<String>,
        category: impl Into<String>,
        start: glib::DateTime,
        end: glib::DateTime,
        priority: u8,
    ) -> Result<Self, CalendarEventError> {
        if end.to_unix() < start.to_unix() {
            return Err(CalendarEventError::EndBeforeStart);
        }
        let priority = EventPriority::new(priority).map_err(CalendarEventError::InvalidPriority)?;
        Ok(Self {
            id,
            user_id,
            title: title.into(),
            category: category.into(),
            start,
            end,
            priority,
        })
    }

    #[allow(dead_code)]
    pub fn duration(&self) -> Duration {
        let secs = (self.end.to_unix() - self.start.to_unix()).max(0) as u64;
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
        let start_hm = self
            .start
            .format("%H:%M")
            .map(|s| s.to_string())
            .unwrap_or_default();
        let end_hm = self
            .end
            .format("%H:%M")
            .map(|s| s.to_string())
            .unwrap_or_default();
        format!("{start_hm} – {end_hm}")
    }

    pub fn summary_meta(&self) -> String {
        let day = self
            .start
            .format("%a %b %-d")
            .map(|s| s.to_string())
            .unwrap_or_default();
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

    #[test]
    fn validates_priority_and_dates() {
        let start = glib::DateTime::from_utc(2026, 12, 24, 14, 0, 0.0).unwrap();
        let end = glib::DateTime::from_utc(2026, 12, 24, 15, 30, 0.0).unwrap();

        let event = CalendarEvent::new(1, "Design review", "Work", start.clone(), end.clone(), 2)
            .expect("valid event");
        assert_eq!(event.category, "Work");
        assert_eq!(event.priority.get(), 2);
        assert_eq!(event.duration(), Duration::from_secs(5400));

        assert!(CalendarEvent::new(2, "Bad low", "Work", start.clone(), end.clone(), 0).is_err());
        assert!(CalendarEvent::new(3, "Bad high", "Work", start.clone(), end.clone(), 4).is_err());
        assert!(CalendarEvent::new(4, "Reversed", "Work", end, start, 2).is_err());
    }
}
