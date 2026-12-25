//! Unified JSON context provider fed to Kumo on every popup open.
//!
//! Combines:
//! - Beeper Desktop local REST API messages from the past 30 days
//! - Gmail API emails from the past 30 days
//! - Backend tasks and calendar events in the [now - 30d, now + 30d] window
//!
//! Intentionally stateless (does not track/skip already-processed items) so Kumo
//! always sees the complete rolling 30-day window.

pub mod beeper;
pub mod gmail;

use gtk::glib;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::api::ApiClient;
use crate::model::{CalendarEvent, Task, time};

pub const CONTEXT_PAST_DAYS: i32 = 30;
pub const CONTEXT_FUTURE_DAYS: i32 = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContextSourceKind {
    Beeper,
    Gmail,
    Task,
    CalendarEvent,
}

/// One normalized context record (email, Beeper text message, task, or event)
/// serialized into JSON for the LLM.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ContextItem {
    pub id: String,
    pub source: ContextSourceKind,
    pub channel: String,
    pub sender: String,
    pub timestamp: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    pub body: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<serde_json::Value>,
}

/// Complete on-open JSON snapshot fed to Kumo.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ContextSnapshot {
    pub generated_at: String,
    pub window_past_days: i32,
    pub window_future_days: i32,
    pub messages: Vec<ContextItem>,
    pub existing_tasks: Vec<ContextItem>,
    pub existing_events: Vec<ContextItem>,
}

impl ContextSnapshot {
    pub fn to_pretty_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".into())
    }

    pub fn has_messages(&self) -> bool {
        !self.messages.is_empty()
    }
}

/// Pluggable external message/email source producing `ContextItem`s.
pub trait ContextSource: Send + Sync {
    fn name(&self) -> &'static str;
    fn is_configured(&self) -> bool;
    fn fetch_since(&self, since_unix: i64) -> Result<Vec<ContextItem>, String>;
}

/// Aggregator class that collects past-30-day messages/emails plus ±30-day
/// backend tasks and calendar events into a single JSON `ContextSnapshot`.
pub struct ContextFeed {
    sources: Vec<Box<dyn ContextSource>>,
}

impl ContextFeed {
    /// Builds the default feed configured from environment variables & local config files.
    pub fn from_env() -> Self {
        Self {
            sources: vec![
                Box::new(beeper::BeeperSource::from_env()),
                Box::new(gmail::GmailSource::from_env()),
            ],
        }
    }

    #[allow(dead_code)]
    pub fn with_sources(sources: Vec<Box<dyn ContextSource>>) -> Self {
        Self { sources }
    }

    /// Collects the full rolling context window ([-30d, +30d] tasks/events and
    /// past-30d messages/emails) without filtering previously seen IDs.
    pub fn collect(&self, api: &ApiClient, user_id: u64) -> (ContextSnapshot, Vec<String>) {
        let now = glib::DateTime::now_utc().expect("UTC time available");
        let past_30 = now.add_days(-CONTEXT_PAST_DAYS).unwrap_or_else(|_| now.clone());
        let future_30 = now
            .add_days(CONTEXT_FUTURE_DAYS)
            .unwrap_or_else(|_| now.clone());
        let since_unix = past_30.to_unix();

        let mut messages = Vec::new();
        let mut warnings = Vec::new();

        for src in &self.sources {
            if !src.is_configured() {
                continue;
            }
            match src.fetch_since(since_unix) {
                Ok(mut items) => messages.append(&mut items),
                Err(err) => warnings.push(format!("{}: {err}", src.name())),
            }
        }
        messages.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));

        let existing_tasks = match api.get_user_tasks_in_range(user_id, &past_30, &future_30) {
            Ok(tasks) => tasks.iter().map(task_to_context_item).collect(),
            Err(err) => {
                warnings.push(format!("backend tasks: {err}"));
                Vec::new()
            }
        };

        let existing_events = match api.get_user_events_in_range(user_id, &past_30, &future_30) {
            Ok(events) => events.iter().map(event_to_context_item).collect(),
            Err(err) => {
                warnings.push(format!("backend events: {err}"));
                Vec::new()
            }
        };

        let snapshot = ContextSnapshot {
            generated_at: time::to_rfc3339(&now),
            window_past_days: CONTEXT_PAST_DAYS,
            window_future_days: CONTEXT_FUTURE_DAYS,
            messages,
            existing_tasks,
            existing_events,
        };

        (snapshot, warnings)
    }

    /// Human-readable summary of configured sources (used in the Settings popover).
    pub fn status_summary(&self) -> String {
        let parts: Vec<String> = self
            .sources
            .iter()
            .map(|s| {
                if s.is_configured() {
                    format!("{}: configured", s.name())
                } else {
                    format!("{}: not configured", s.name())
                }
            })
            .collect();
        parts.join(" · ")
    }
}

pub fn task_to_context_item(task: &Task) -> ContextItem {
    ContextItem {
        id: format!("task:{}", task.id),
        source: ContextSourceKind::Task,
        channel: if task.category.is_empty() {
            "Task".into()
        } else {
            task.category.clone()
        },
        sender: "Kumo".into(),
        timestamp: time::to_rfc3339(&task.deadline),
        subject: Some(task.title.clone()),
        body: task.summary_meta(),
        metadata: Some(json!({
            "task_id": task.id,
            "deadline": time::to_rfc3339(&task.deadline),
            "work_time_hours": task.work_time_hours,
            "priority": task.priority.get(),
            "enjoyment": task.enjoyment.get(),
            "finished": task.finished,
        })),
    }
}

pub fn event_to_context_item(ev: &CalendarEvent) -> ContextItem {
    ContextItem {
        id: format!("event:{}", ev.id),
        source: ContextSourceKind::CalendarEvent,
        channel: if ev.category.is_empty() {
            "Calendar".into()
        } else {
            ev.category.clone()
        },
        sender: "Kumo".into(),
        timestamp: time::to_rfc3339(&ev.start),
        subject: Some(ev.title.clone()),
        body: ev.summary_meta(),
        metadata: Some(json!({
            "event_id": ev.id,
            "start_time": time::to_rfc3339(&ev.start),
            "end_time": time::to_rfc3339(&ev.end),
            "priority": ev.priority.get(),
        })),
    }
}
