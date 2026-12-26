//! `Task` domain object.
//!
//! Fields:
//! - `category`: grouping label (e.g. `"Work"`, `"Health"`, `"Personal"`)
//! - `deadline`: target completion date/time
//! - `enjoyment`: enjoyment factor in `1..=10`
//! - `priority`: importance in `1..=10`
//! - `work_time_hours`: estimated effort duration in hours (`> 0.0`)
//! - `finished`: completion state, always initialized to `false` (0)

use chrono::{DateTime, FixedOffset};
use serde::{Deserialize, Serialize};
use std::fmt;

use super::rating::{Enjoyment, TaskPriority};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TaskError {
    InvalidRating(String),
    InvalidTitle,
    InvalidWorkTimeHours,
}

impl fmt::Display for TaskError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRating(err) => write!(f, "invalid task rating: {err}"),
            Self::InvalidTitle => write!(f, "task title must not be empty"),
            Self::InvalidWorkTimeHours => {
                write!(f, "task work_time_hours must be finite and > 0")
            }
        }
    }
}

impl std::error::Error for TaskError {}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub id: u64,
    #[serde(default)]
    pub user_id: u64,
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub category: String,
    pub deadline: DateTime<FixedOffset>,
    pub enjoyment: Enjoyment,
    pub priority: TaskPriority,
    pub work_time_hours: f64,
    #[serde(default)]
    pub finished: bool,
}

impl Task {
    /// Creates a new unfinished task (`finished` initializes to `false`).
    pub fn new(
        id: u64,
        title: impl Into<String>,
        category: impl Into<String>,
        deadline: DateTime<FixedOffset>,
        enjoyment: u8,
        priority: u8,
        work_time_hours: f64,
    ) -> Result<Self, TaskError> {
        Self::for_user(
            id,
            0,
            title,
            category,
            deadline,
            enjoyment,
            priority,
            work_time_hours,
            false,
        )
    }

    /// Reconstructs a task with explicit `user_id` and `finished` state (used by API DTOs).
    #[allow(clippy::too_many_arguments)]
    pub fn for_user(
        id: u64,
        user_id: u64,
        title: impl Into<String>,
        category: impl Into<String>,
        deadline: DateTime<FixedOffset>,
        enjoyment: u8,
        priority: u8,
        work_time_hours: f64,
        finished: bool,
    ) -> Result<Self, TaskError> {
        let title: String = title.into();
        if title.trim().is_empty() {
            return Err(TaskError::InvalidTitle);
        }
        if !work_time_hours.is_finite() || work_time_hours <= 0.0 {
            return Err(TaskError::InvalidWorkTimeHours);
        }
        Ok(Self {
            id,
            user_id,
            title,
            description: String::new(),
            category: category.into(),
            deadline,
            enjoyment: Enjoyment::new(enjoyment)
                .map_err(|err| TaskError::InvalidRating(err.to_string()))?,
            priority: TaskPriority::new(priority)
                .map_err(|err| TaskError::InvalidRating(err.to_string()))?,
            work_time_hours,
            finished,
        })
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn user_id(&self) -> u64 {
        self.user_id
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn description(&self) -> &str {
        &self.description
    }

    pub fn category(&self) -> &str {
        &self.category
    }

    pub fn deadline(&self) -> DateTime<FixedOffset> {
        self.deadline
    }

    pub fn enjoyment(&self) -> Enjoyment {
        self.enjoyment
    }

    pub fn priority(&self) -> TaskPriority {
        self.priority
    }

    pub fn work_time_hours(&self) -> f64 {
        self.work_time_hours
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }

    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = description.into();
        self
    }

    pub fn set_finished(&mut self, finished: bool) {
        self.finished = finished;
    }

    pub fn mark_finished(&mut self) {
        self.finished = true;
    }

    pub fn work_time_label(&self) -> String {
        let total_mins = (self.work_time_hours * 60.0).round() as u64;
        let hours = total_mins / 60;
        let mins = total_mins % 60;
        match (hours, mins) {
            (0, m) => format!("{m}m"),
            (h, 0) => format!("{h}h"),
            (h, m) => format!("{h}h {m}m"),
        }
    }

    pub fn deadline_label(&self) -> String {
        self.deadline.format("%b %-d").to_string()
    }

    pub fn summary_meta(&self) -> String {
        format!(
            "{} · Due {} · {} · P{} · Fun {}",
            self.category,
            self.deadline_label(),
            self.work_time_label(),
            self.priority.get(),
            self.enjoyment
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_date() -> DateTime<FixedOffset> {
        DateTime::parse_from_str("2026-12-24T18:00:00+00:00", "%Y-%m-%dT%H:%M:%S%z")
            .expect("valid date")
    }

    #[test]
    fn initializes_finished_to_false() {
        let task = Task::new(1, "Write schema", "Work", sample_date(), 7, 9, 1.5)
            .expect("valid task");
        assert!(!task.finished);
        assert!(!task.is_finished());
        assert_eq!(task.user_id(), 0);
        assert_eq!(task.category(), "Work");
        assert_eq!(task.enjoyment().get(), 7);
        assert_eq!(task.priority().get(), 9);
        assert_eq!(task.work_time_hours(), 1.5);
        assert_eq!(task.work_time_label(), "1h 30m");
    }

    #[test]
    fn rejects_invalid_title_rating_or_work_time() {
        assert!(Task::new(1, "   ", "Work", sample_date(), 5, 5, 0.5).is_err());
        assert!(Task::new(1, "Bad", "Work", sample_date(), 0, 5, 0.5).is_err());
        assert!(Task::new(1, "Bad", "Work", sample_date(), 11, 5, 0.5).is_err());
        assert!(Task::new(1, "Bad", "Work", sample_date(), 5, 0, 0.5).is_err());
        assert!(Task::new(1, "Bad", "Work", sample_date(), 5, 11, 0.5).is_err());
        assert!(Task::new(1, "Bad", "Work", sample_date(), 5, 5, 0.0).is_err());
        assert!(Task::new(1, "Bad", "Work", sample_date(), 5, 5, -1.0).is_err());
        assert!(Task::new(1, "Bad", "Work", sample_date(), 5, 5, f64::NAN).is_err());
    }

    #[test]
    fn setters_and_labels() {
        let mut task = Task::new(2, "Run", "Health", sample_date(), 8, 4, 0.75)
            .expect("valid task")
            .with_description("5k easy run");
        assert_eq!(task.description(), "5k easy run");
        assert_eq!(task.work_time_label(), "45m");
        assert_eq!(task.deadline_label(), "Dec 24");
        assert!(task.summary_meta().contains("Health"));
        task.mark_finished();
        assert!(task.is_finished());
        task.set_finished(false);
        assert!(!task.is_finished());
    }

    #[test]
    fn serde_roundtrip_defaults() {
        let task = Task::new(3, "Read", "Personal", sample_date(), 6, 5, 2.0)
            .expect("valid task");
        let json = serde_json::to_string(&task).expect("serialize");
        let back: Task = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, task);

        let minimal = format!(
            r#"{{"id":4,"title":"T","category":"C","deadline":"{}","enjoyment":{},"priority":{},"work_time_hours":1.0}}"#,
            task.deadline.to_rfc3339(),
            task.enjoyment.get(),
            task.priority.get()
        );
        let parsed: Task = serde_json::from_str(&minimal).expect("deserialize minimal");
        assert!(!parsed.finished);
        assert!(parsed.description.is_empty());
    }
}
