//! `Task` domain object.
//!
//! Fields:
//! - `category`: grouping label (e.g. `"Work"`, `"Health"`, `"Personal"`)
//! - `deadline`: target completion date/time
//! - `enjoyment`: enjoyment factor in `1..=10`
//! - `priority`: importance in `1..=10`
//! - `work_time`: estimated effort duration
//! - `finished`: completion state, always initialized to `false` (0)

use gtk::glib;
use std::time::Duration;

use crate::model::rating::{Enjoyment, OutOfRangeError, TaskPriority};

#[derive(Clone, Debug)]
pub struct Task {
    pub id: u64,
    #[allow(dead_code)]
    pub user_id: u64,
    pub title: String,
    pub category: String,
    pub deadline: glib::DateTime,
    pub enjoyment: Enjoyment,
    pub priority: TaskPriority,
    pub work_time: Duration,
    pub finished: bool,
}

impl Task {
    /// Creates a new unfinished task (`finished` initializes to `false`).
    pub fn new(
        id: u64,
        title: impl Into<String>,
        category: impl Into<String>,
        deadline: glib::DateTime,
        enjoyment: u8,
        priority: u8,
        work_time: Duration,
    ) -> Result<Self, OutOfRangeError> {
        Self::for_user(id, 0, title, category, deadline, enjoyment, priority, work_time, false)
    }

    /// Reconstructs a task with explicit `user_id` and `finished` state (used by API DTOs).
    #[allow(clippy::too_many_arguments)]
    pub fn for_user(
        id: u64,
        user_id: u64,
        title: impl Into<String>,
        category: impl Into<String>,
        deadline: glib::DateTime,
        enjoyment: u8,
        priority: u8,
        work_time: Duration,
        finished: bool,
    ) -> Result<Self, OutOfRangeError> {
        Ok(Self {
            id,
            user_id,
            title: title.into(),
            category: category.into(),
            deadline,
            enjoyment: Enjoyment::new(enjoyment)?,
            priority: TaskPriority::new(priority)?,
            work_time,
            finished,
        })
    }

    #[allow(dead_code)]
    pub fn set_finished(&mut self, finished: bool) {
        self.finished = finished;
    }

    #[allow(dead_code)]
    pub fn mark_finished(&mut self) {
        self.finished = true;
    }

    pub fn work_time_label(&self) -> String {
        let total_mins = self.work_time.as_secs() / 60;
        let hours = total_mins / 60;
        let mins = total_mins % 60;
        match (hours, mins) {
            (0, m) => format!("{m}m"),
            (h, 0) => format!("{h}h"),
            (h, m) => format!("{h}h {m}m"),
        }
    }

    pub fn deadline_label(&self) -> String {
        self.deadline
            .format("%b %-d")
            .map(|s| s.to_string())
            .unwrap_or_default()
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

    fn sample_date() -> glib::DateTime {
        glib::DateTime::from_utc(2026, 12, 24, 18, 0, 0.0).unwrap()
    }

    #[test]
    fn initializes_finished_to_false() {
        let task = Task::new(
            1,
            "Write schema",
            "Work",
            sample_date(),
            7,
            9,
            Duration::from_secs(5400),
        )
        .expect("valid task");
        assert!(!task.finished);
        assert_eq!(task.category, "Work");
        assert_eq!(task.enjoyment.get(), 7);
        assert_eq!(task.priority.get(), 9);
        assert_eq!(task.work_time_label(), "1h 30m");
    }

    #[test]
    fn rejects_invalid_enjoyment_or_priority() {
        assert!(Task::new(1, "Bad", "Work", sample_date(), 0, 5, Duration::from_secs(600)).is_err());
        assert!(Task::new(1, "Bad", "Work", sample_date(), 11, 5, Duration::from_secs(600)).is_err());
        assert!(Task::new(1, "Bad", "Work", sample_date(), 5, 0, Duration::from_secs(600)).is_err());
        assert!(Task::new(1, "Bad", "Work", sample_date(), 5, 11, Duration::from_secs(600)).is_err());
    }
}
