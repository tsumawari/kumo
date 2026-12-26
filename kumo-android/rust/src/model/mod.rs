pub mod calendar_event;
pub mod calendar_projection;
pub mod rating;
pub mod task;
pub mod time;

pub use calendar_event::{CalendarEvent, EventError, EventTone};
pub use calendar_projection::project_schedule;
pub use rating::{BoundedRating, Enjoyment, EventPriority, RatingOutOfRange, TaskPriority};
pub use task::{Task, TaskError};
pub use time::{User, format_rfc3339, now_local, parse_rfc3339};

use chrono::{DateTime, Datelike, Duration, FixedOffset, Months};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScheduleView {
    Daily,
    Weekly,
    Monthly,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CalendarBlock {
    pub event_id: u64,
    pub title: String,
    pub subtitle: String,
    pub start: f64,
    pub end: f64,
    pub tone: EventTone,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeadlineMarker {
    pub task_id: u64,
    pub title: String,
    pub unit_pos: f64,
    pub priority: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CalendarColumn {
    pub title: String,
    pub subtitle: String,
    pub is_current: bool,
    pub now_marker: Option<f64>,
    pub blocks: Vec<CalendarBlock>,
    pub deadlines: Vec<DeadlineMarker>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CalendarSpec {
    pub view: ScheduleView,
    pub period_label: String,
    pub units_per_column: usize,
    pub unit_labels: Vec<String>,
    pub row_height: f64,
    pub initial_scroll_unit: f64,
    pub columns: Vec<CalendarColumn>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeriodCursor {
    pub offset: i32,
}

impl PeriodCursor {
    pub const fn current() -> Self {
        Self { offset: 0 }
    }

    pub fn step(&mut self, delta: i32) {
        self.offset += delta;
    }

    pub fn reset(&mut self) {
        self.offset = 0;
    }

    pub fn anchor(self, view: ScheduleView, now: DateTime<FixedOffset>) -> DateTime<FixedOffset> {
        match view {
            ScheduleView::Daily => now + Duration::days(i64::from(self.offset) * 7),
            ScheduleView::Weekly => add_months_signed(now, self.offset),
            ScheduleView::Monthly => add_months_signed(now, self.offset * 12),
        }
    }
}

fn add_months_signed(dt: DateTime<FixedOffset>, delta: i32) -> DateTime<FixedOffset> {
    if delta >= 0 {
        dt.checked_add_months(Months::new(delta as u32)).unwrap_or(dt)
    } else {
        dt.checked_sub_months(Months::new(delta.unsigned_abs())).unwrap_or(dt)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Proposal {
    Task {
        proposal_id: u64,
        task: Task,
    },
    Event {
        proposal_id: u64,
        event: CalendarEvent,
    },
    DeleteEvent {
        proposal_id: u64,
        event: CalendarEvent,
    },
}

impl Proposal {
    pub fn proposal_id(&self) -> u64 {
        match self {
            Proposal::Task { proposal_id, .. }
            | Proposal::Event { proposal_id, .. }
            | Proposal::DeleteEvent { proposal_id, .. } => *proposal_id,
        }
    }

    pub fn with_id(mut self, id: u64) -> Self {
        match &mut self {
            Proposal::Task { proposal_id, .. }
            | Proposal::Event { proposal_id, .. }
            | Proposal::DeleteEvent { proposal_id, .. } => *proposal_id = id,
        }
        self
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UserWeights {
    #[serde(default, skip_serializing)]
    pub user_id: u64,
    pub importance_weight: f64,
    pub time_of_work_weight: f64,
    pub deadline_weight: f64,
    pub thresh_work: f64,
    pub importance_exponent: f64,
    pub pressure_component: f64,
    pub deadline_buffer: f64,
    pub enjoyment_weight: f64,
    pub slack_deadline_weight: f64,
    pub deadline_cap: f64,
}

impl Default for UserWeights {
    fn default() -> Self {
        Self {
            user_id: 0,
            importance_weight: 1.0,
            time_of_work_weight: 1.0,
            deadline_weight: 0.25,
            thresh_work: 0.0,
            importance_exponent: 1.5,
            pressure_component: 1.2,
            deadline_buffer: 1.0,
            enjoyment_weight: 1.2,
            slack_deadline_weight: 3.0,
            deadline_cap: 168.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UserProfile {
    pub description: String,
    pub system_prompt_extra: String,
    pub context_past_days: i32,
    pub context_future_days: i32,
    pub temperature: f32,
    pub max_tokens: u32,
}

impl Default for UserProfile {
    fn default() -> Self {
        Self {
            description: String::new(),
            system_prompt_extra: String::new(),
            context_past_days: 3,
            context_future_days: 14,
            temperature: 0.4,
            max_tokens: 1024,
        }
    }
}

pub fn weekday_zero_based(dt: &DateTime<FixedOffset>) -> usize {
    dt.weekday().num_days_from_monday() as usize
}
