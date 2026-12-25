//! Domain models shared across Kumo's UI components.
//!
//! Kept free of GTK widgets so the next iteration can swap `demo_data` for the
//! Go backend API without rewriting UI components.

pub mod calendar_event;
pub mod calendar_projection;
pub mod rating;
pub mod task;
pub mod time;
pub mod user;

pub use calendar_event::CalendarEvent;
pub use task::Task;
pub use user::User;

use gtk::glib;

/// Top-level pages switchable from the shared top bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Chat,
    Schedule,
}

impl Page {
    pub const ALL: &'static [(Self, &'static str)] = &[
        (Self::Chat, "Chat"),
        (Self::Schedule, "Schedule"),
    ];

    pub fn stack_name(self) -> &'static str {
        match self {
            Self::Chat => "chat",
            Self::Schedule => "schedule",
        }
    }
}

/// Author of a chat message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sender {
    User,
    Kumo,
}

/// A single message in the chat history.
#[derive(Clone, Debug)]
pub struct ChatMessage {
    pub sender: Sender,
    pub body: String,
    pub timestamp: String,
}

/// Category of an item waiting for user approval in the right-hand queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProposalKind {
    Task,
    Event,
    DeleteEvent,
}

impl ProposalKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Task => "Task",
            Self::Event => "Schedule",
            Self::DeleteEvent => "Delete",
        }
    }

    pub fn css_class(self) -> &'static str {
        match self {
            Self::Task => "kind-task",
            Self::Event => "kind-event",
            Self::DeleteEvent => "kind-delete",
        }
    }

    pub fn accept_label(self, busy: bool) -> &'static str {
        match (self, busy) {
            (Self::DeleteEvent, true) => "Deleting…",
            (Self::DeleteEvent, false) => "Accept",
            (_, true) => "Adding…",
            (_, false) => "Add",
        }
    }
}

/// A pending create or delete action proposed by Kumo for Accept / Cancel review.
#[derive(Clone, Debug)]
pub enum Proposal {
    Task(Task),
    Event(CalendarEvent),
    DeleteEvent {
        proposal_id: u64,
        event: CalendarEvent,
    },
}

impl Proposal {
    pub fn id(&self) -> u64 {
        match self {
            Self::Task(t) => t.id,
            Self::Event(e) => e.id,
            Self::DeleteEvent { proposal_id, .. } => *proposal_id,
        }
    }

    pub fn set_id(&mut self, id: u64) {
        match self {
            Self::Task(t) => t.id = id,
            Self::Event(e) => e.id = id,
            Self::DeleteEvent { proposal_id, .. } => *proposal_id = id,
        }
    }

    pub fn kind(&self) -> ProposalKind {
        match self {
            Self::Task(_) => ProposalKind::Task,
            Self::Event(_) => ProposalKind::Event,
            Self::DeleteEvent { .. } => ProposalKind::DeleteEvent,
        }
    }

    pub fn title(&self) -> &str {
        match self {
            Self::Task(t) => &t.title,
            Self::Event(e) => &e.title,
            Self::DeleteEvent { event, .. } => &event.title,
        }
    }

    #[allow(dead_code)]
    pub fn category(&self) -> &str {
        match self {
            Self::Task(t) => &t.category,
            Self::Event(e) => &e.category,
            Self::DeleteEvent { event, .. } => &event.category,
        }
    }

    pub fn meta(&self) -> String {
        match self {
            Self::Task(t) => t.summary_meta(),
            Self::Event(e) => e.summary_meta(),
            Self::DeleteEvent { event, .. } => {
                format!("Delete #{} · {}", event.id, event.summary_meta())
            }
        }
    }
}

/// Calendar granularity selector on the Schedule page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScheduleView {
    /// 1 week shown as 7 day columns, subdivided vertically into 24 hours.
    Daily,
    /// 1 month shown as 4 week columns, subdivided vertically into 7 days.
    Weekly,
    /// 1 year shown as 12 month columns, subdivided vertically into 4 weeks.
    Monthly,
}

impl ScheduleView {
    pub const ALL: &'static [(Self, &'static str)] = &[
        (Self::Daily, "Daily"),
        (Self::Weekly, "Weekly"),
        (Self::Monthly, "Monthly"),
    ];
}

/// Accent palette for calendar blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventTone {
    Sky,
    Deep,
    Mint,
    Warm,
}

impl EventTone {
    /// Fill `(r, g, b, a)` and accent stripe `(r, g, b)` for Cairo rendering.
    pub fn rgba(self) -> ((f64, f64, f64, f64), (f64, f64, f64)) {
        match self {
            Self::Sky => ((0.29, 0.64, 0.87, 0.90), (0.12, 0.43, 0.69)),
            Self::Deep => ((0.18, 0.45, 0.74, 0.92), (0.09, 0.25, 0.48)),
            Self::Mint => ((0.24, 0.67, 0.62, 0.88), (0.12, 0.47, 0.43)),
            Self::Warm => ((0.91, 0.63, 0.28, 0.90), (0.74, 0.44, 0.13)),
        }
    }
}

/// Visual projection of a `CalendarEvent` onto a column's sub-time unit axis:
/// - `Daily`: hours in `[0.0, 24.0]`
/// - `Weekly`: days in `[0.0, 7.0]` (0 = Mon .. 7 = end of Sun)
/// - `Monthly`: weeks in `[0.0, 4.0]` (0 = W1 .. 4 = end of W4)
#[derive(Clone, Debug)]
pub struct CalendarBlock {
    pub title: String,
    pub subtitle: String,
    pub start: f64,
    pub end: f64,
    pub tone: EventTone,
}

/// Thin horizontal marker line rendered on the calendar for a Task's deadline.
#[derive(Clone, Debug)]
pub struct DeadlineMarker {
    pub title: String,
    pub unit_pos: f64,
    pub priority: u8,
}

/// One vertical column in the calendar grid (a Day, a Week, or a Month).
#[derive(Clone, Debug)]
pub struct CalendarColumn {
    pub header: String,
    pub subheader: String,
    pub is_current: bool,
    pub blocks: Vec<CalendarBlock>,
    pub deadlines: Vec<DeadlineMarker>,
}

/// Complete, view-agnostic specification rendered by `CalendarGrid`.
#[derive(Clone, Debug)]
pub struct CalendarSpec {
    pub period_label: String,
    pub unit_labels: Vec<String>,
    pub units_per_column: usize,
    pub row_height: f64,
    pub initial_scroll_unit: f64,
    /// Optional marker line (e.g., current time in Daily view) in sub-unit coordinates.
    pub now_marker: Option<(usize, f64)>,
    pub columns: Vec<CalendarColumn>,
}

/// Navigation cursor tracking the currently displayed week / month / year.
#[derive(Clone, Copy, Debug)]
pub struct PeriodCursor {
    pub offset: i32,
}

impl PeriodCursor {
    pub fn current() -> Self {
        Self { offset: 0 }
    }

    pub fn step(&mut self, delta: i32) {
        self.offset += delta;
    }

    pub fn reset(&mut self) {
        self.offset = 0;
    }

    /// Anchor `DateTime` for the active view given the user's step offset.
    pub fn anchor(self, view: ScheduleView) -> glib::DateTime {
        let now = glib::DateTime::now_local().expect("local time available");
        match view {
            ScheduleView::Daily => now.add_days(self.offset * 7).unwrap_or(now),
            ScheduleView::Weekly => now.add_months(self.offset).unwrap_or(now),
            ScheduleView::Monthly => now.add_years(self.offset).unwrap_or(now),
        }
    }
}
