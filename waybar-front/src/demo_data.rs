//! Placeholder data for the initial GUI-only iteration of Kumo.
//!
//! Uses the real `Task` and `CalendarEvent` domain objects so the next
//! iteration can swap these generators for Go backend API calls directly.

use gtk::glib;

use crate::model::{
    CalendarBlock, CalendarColumn, CalendarEvent, CalendarSpec, ChatMessage, EventTone,
    PeriodCursor, Proposal, ScheduleView, Sender, Task,
};

#[allow(dead_code)]
pub fn initial_messages() -> Vec<ChatMessage> {
    vec![
        ChatMessage {
            sender: Sender::Kumo,
            body: "Hi! I'm Kumo. Tell me what you want to plan today and I'll queue tasks or calendar events on the right for you to confirm.".into(),
            timestamp: "09:10".into(),
        },
        ChatMessage {
            sender: Sender::User,
            body: "Can you block an afternoon design review and remind me to finish the backend schema plus review PR #14?".into(),
            timestamp: "09:12".into(),
        },
        ChatMessage {
            sender: Sender::Kumo,
            body: "Done! I drafted two tasks and a calendar event in your queue on the right — click Add to accept or Cancel to dismiss each one.".into(),
            timestamp: "09:12".into(),
        },
    ]
}

#[allow(dead_code)]
pub fn initial_proposals() -> Vec<Proposal> {
    let now = glib::DateTime::now_local().expect("local time");
    let tomorrow = now.add_days(1).unwrap_or(now.clone());
    let in_two_days = now.add_days(2).unwrap_or(now.clone());

    let task_schema = Task::new(
        1,
        "Finish backend schema",
        "Work",
        at_hm(&now, 23, 59),
        6,
        9,
        1.5,
    )
    .expect("valid demo task");

    let task_pr = Task::new(
        2,
        "Review PR #14",
        "Work",
        at_hm(&tomorrow, 18, 0),
        7,
        6,
        0.5,
    )
    .expect("valid demo task");

    let event_design = CalendarEvent::new(
        3,
        "Design review",
        "Work",
        at_hm(&in_two_days, 14, 0),
        at_hm(&in_two_days, 15, 30),
        2,
    )
    .expect("valid demo event");

    vec![
        Proposal::Task(task_schema),
        Proposal::Task(task_pr),
        Proposal::Event(event_design),
    ]
}

#[allow(dead_code)]
pub fn placeholder_reply(prompt: &str) -> String {
    let snippet = prompt.trim();
    if snippet.is_empty() {
        "How can I help with your schedule?".into()
    } else {
        format!(
            "Got it — \"{snippet}\". (Placeholder reply: backend integration is coming in the next iteration.)"
        )
    }
}

/// Build the placeholder `CalendarSpec` for the requested view and offset.
pub fn build_calendar(view: ScheduleView, cursor: PeriodCursor) -> CalendarSpec {
    match view {
        ScheduleView::Daily => build_daily_week(cursor),
        ScheduleView::Weekly => build_weekly_month(cursor),
        ScheduleView::Monthly => build_monthly_year(cursor),
    }
}

/// Daily view: 1 week (7 day columns), each column cut into 24 hours.
fn build_daily_week(cursor: PeriodCursor) -> CalendarSpec {
    let today = glib::DateTime::now_local().expect("local time");
    let anchor = cursor.anchor(ScheduleView::Daily);
    let days_from_monday = anchor.day_of_week() - 1;
    let monday = anchor.add_days(-days_from_monday).unwrap_or(anchor.clone());
    let sunday = monday.add_days(6).unwrap_or(monday.clone());

    let period_label = format!(
        "{} – {}",
        fmt_dt(&monday, "%b %-d"),
        fmt_dt(&sunday, "%b %-d, %Y")
    );

    let day_names = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    let mut now_marker = None;
    let mut columns = Vec::with_capacity(7);

    for (idx, name) in day_names.iter().enumerate() {
        let day = monday.add_days(idx as i32).unwrap_or(monday.clone());
        let is_today = same_ymd(&day, &today);
        if is_today {
            let frac_hour = today.hour() as f64 + today.minute() as f64 / 60.0;
            now_marker = Some((idx, frac_hour));
        }

        let events: Vec<CalendarEvent> = match idx {
            0 => vec![
                day_event(10, "Gym session", "Health", &day, (7, 30), (8, 30), 1),
                day_event(11, "Deep work", "Work", &day, (10, 0), (13, 0), 2),
                day_event(12, "Sync w/ Alex", "Work", &day, (15, 0), (16, 0), 3),
            ],
            1 => vec![
                day_event(20, "Team standup", "Work", &day, (9, 30), (10, 15), 3),
                day_event(21, "API planning", "Work", &day, (13, 30), (15, 30), 2),
            ],
            2 => vec![
                day_event(30, "Lunch w/ Sam", "Social", &day, (12, 0), (13, 0), 1),
                day_event(31, "Kumo UI polish", "Work", &day, (14, 0), (17, 0), 2),
            ],
            3 => vec![
                day_event(40, "Standup", "Work", &day, (9, 30), (10, 15), 3),
                day_event(41, "Design review", "Work", &day, (14, 0), (15, 30), 2),
                day_event(42, "Dentist", "Health", &day, (16, 30), (17, 30), 3),
            ],
            4 => vec![
                day_event(50, "Sprint demo", "Work", &day, (11, 0), (12, 0), 3),
                day_event(51, "Code review", "Work", &day, (14, 30), (16, 30), 2),
            ],
            5 => vec![day_event(60, "Morning run", "Health", &day, (9, 0), (10, 30), 1)],
            _ => vec![day_event(70, "Weekly prep", "Personal", &day, (17, 0), (18, 30), 1)],
        };

        let blocks = events
            .iter()
            .map(|ev| CalendarBlock {
                title: ev.title.clone(),
                subtitle: format!("{} · P{}", ev.time_range_label(), ev.priority.get()),
                start: ev.start.hour() as f64 + ev.start.minute() as f64 / 60.0,
                end: ev.end.hour() as f64 + ev.end.minute() as f64 / 60.0,
                tone: ev.tone(),
            })
            .collect();

        columns.push(CalendarColumn {
            header: (*name).into(),
            subheader: fmt_dt(&day, "%-d"),
            is_current: is_today,
            blocks,
            deadlines: Vec::new(),
        });
    }

    let unit_labels = (0..24).map(|h| format!("{h:02}:00")).collect();

    CalendarSpec {
        period_label,
        unit_labels,
        units_per_column: 24,
        row_height: 44.0,
        initial_scroll_unit: 7.0,
        now_marker,
        columns,
    }
}

/// Weekly view: 4 weeks in 1 month (4 week columns), each week cut into 7 days.
fn build_weekly_month(cursor: PeriodCursor) -> CalendarSpec {
    let today = glib::DateTime::now_local().expect("local time");
    let anchor = cursor.anchor(ScheduleView::Weekly);
    let period_label = fmt_dt(&anchor, "%B %Y");
    let month_short = fmt_dt(&anchor, "%b");
    let same_month = anchor.year() == today.year() && anchor.month() == today.month();
    let current_week_idx = ((today.day_of_month() - 1) / 7).min(3) as usize;

    let ranges = ["1 – 7", "8 – 14", "15 – 21", "22 – 28"];
    let mut columns = Vec::with_capacity(4);

    for (idx, range) in ranges.iter().enumerate() {
        let blocks = match idx {
            0 => vec![
                block("Architecture kickoff", "Mon – Tue · P2", 0.1, 1.9, EventTone::Sky),
                block("Backend milestone", "Thu · P3", 3.1, 3.9, EventTone::Deep),
            ],
            1 => vec![
                block("UI prototype sprint", "Mon – Wed · P1", 0.1, 2.9, EventTone::Mint),
                block("Team offsite", "Fri · P2", 4.1, 4.9, EventTone::Warm),
            ],
            2 => vec![
                block("Calendar sync work", "Tue – Thu · P2", 1.1, 3.9, EventTone::Sky),
                block("Weekend hike", "Sat · P1", 5.1, 5.9, EventTone::Mint),
            ],
            _ => vec![
                block("Release prep", "Mon – Wed · P3", 0.1, 2.9, EventTone::Deep),
                block("Demo day", "Fri · P3", 4.1, 4.9, EventTone::Warm),
            ],
        };

        columns.push(CalendarColumn {
            header: format!("Week {}", idx + 1),
            subheader: format!("{month_short} {range}"),
            is_current: same_month && idx == current_week_idx,
            blocks,
            deadlines: Vec::new(),
        });
    }

    let now_marker = if same_month {
        let day_idx = (today.day_of_week() - 1) as f64 + 0.5;
        Some((current_week_idx, day_idx))
    } else {
        None
    };

    let unit_labels = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
        .into_iter()
        .map(String::from)
        .collect();

    CalendarSpec {
        period_label,
        unit_labels,
        units_per_column: 7,
        row_height: 62.0,
        initial_scroll_unit: 0.0,
        now_marker,
        columns,
    }
}

/// Monthly view: 12 months in 1 year (12 month columns), each month cut into 4 weeks.
fn build_monthly_year(cursor: PeriodCursor) -> CalendarSpec {
    let today = glib::DateTime::now_local().expect("local time");
    let anchor = cursor.anchor(ScheduleView::Monthly);
    let year = anchor.year();
    let period_label = format!("{year}");
    let same_year = year == today.year();
    let current_month_idx = (today.month() - 1).clamp(0, 11) as usize;

    let months = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let mut columns = Vec::with_capacity(12);

    for (idx, name) in months.iter().enumerate() {
        let blocks = match idx {
            0 => vec![block("Q1 Goals", "W1 – W2", 0.1, 1.9, EventTone::Sky)],
            2 => vec![block("Alpha", "W2 – W3", 1.1, 2.9, EventTone::Deep)],
            4 => vec![block("Conference", "W3", 2.1, 2.9, EventTone::Warm)],
            6 => vec![block("Summer", "W1 – W3", 0.1, 2.8, EventTone::Mint)],
            8 => vec![block("Beta", "W2 – W4", 1.1, 3.9, EventTone::Sky)],
            10 => vec![block("Audit", "W1 – W2", 0.1, 1.8, EventTone::Deep)],
            11 => vec![
                block("v1.0", "W2", 1.1, 1.9, EventTone::Mint),
                block("Wrap-up", "W4", 3.1, 3.9, EventTone::Warm),
            ],
            _ => vec![],
        };

        columns.push(CalendarColumn {
            header: (*name).into(),
            subheader: format!("{year}"),
            is_current: same_year && idx == current_month_idx,
            blocks,
            deadlines: Vec::new(),
        });
    }

    let now_marker = if same_year {
        let week_frac = ((today.day_of_month() - 1) as f64 / 7.5).clamp(0.0, 3.95);
        Some((current_month_idx, week_frac))
    } else {
        None
    };

    let unit_labels = ["W1", "W2", "W3", "W4"]
        .into_iter()
        .map(String::from)
        .collect();

    CalendarSpec {
        period_label,
        unit_labels,
        units_per_column: 4,
        row_height: 105.0,
        initial_scroll_unit: 0.0,
        now_marker,
        columns,
    }
}

fn day_event(
    id: u64,
    title: &str,
    category: &str,
    day: &glib::DateTime,
    start_hm: (i32, i32),
    end_hm: (i32, i32),
    priority: u8,
) -> CalendarEvent {
    CalendarEvent::new(
        id,
        title,
        category,
        at_hm(day, start_hm.0, start_hm.1),
        at_hm(day, end_hm.0, end_hm.1),
        priority,
    )
    .expect("valid demo calendar event")
}

fn at_hm(day: &glib::DateTime, hour: i32, minute: i32) -> glib::DateTime {
    glib::DateTime::from_local(day.year(), day.month(), day.day_of_month(), hour, minute, 0.0)
        .unwrap_or_else(|_| day.clone())
}

fn block(title: &str, subtitle: &str, start: f64, end: f64, tone: EventTone) -> CalendarBlock {
    CalendarBlock {
        title: title.into(),
        subtitle: subtitle.into(),
        start,
        end,
        tone,
    }
}

fn fmt_dt(dt: &glib::DateTime, pattern: &str) -> String {
    dt.format(pattern)
        .map(|s| s.to_string())
        .unwrap_or_default()
}

fn same_ymd(a: &glib::DateTime, b: &glib::DateTime) -> bool {
    a.year() == b.year() && a.month() == b.month() && a.day_of_month() == b.day_of_month()
}
