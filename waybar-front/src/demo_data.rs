//! Placeholder data for the initial GUI-only iteration of Kumo.
//!
//! All mock messages, proposal cards, and schedule entries live here so they
//! can be replaced cleanly by backend calls in the next iteration.

use gtk::glib;

use crate::model::{
    CalendarColumn, CalendarEvent, CalendarSpec, ChatMessage, EventTone, PeriodCursor, Proposal,
    ProposalKind, ScheduleView, Sender,
};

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

pub fn initial_proposals() -> Vec<Proposal> {
    vec![
        Proposal {
            id: 1,
            kind: ProposalKind::Task,
            title: "Finish backend schema".into(),
            meta: "Today · Priority: High".into(),
        },
        Proposal {
            id: 2,
            kind: ProposalKind::Task,
            title: "Review PR #14".into(),
            meta: "Tomorrow · ~30 min".into(),
        },
        Proposal {
            id: 3,
            kind: ProposalKind::Event,
            title: "Design review".into(),
            meta: "Thu 14:00 – 15:30 · Room 3".into(),
        },
    ]
}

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
    // glib::DateTime::day_of_week(): 1 = Monday .. 7 = Sunday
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

        let events = match idx {
            0 => vec![
                ev("Gym session", "07:30 – 08:30", 7.5, 8.5, EventTone::Mint),
                ev("Deep work", "10:00 – 13:00", 10.0, 13.0, EventTone::Sky),
                ev("Sync w/ Alex", "15:00 – 16:00", 15.0, 16.0, EventTone::Deep),
            ],
            1 => vec![
                ev("Team standup", "09:30 – 10:15", 9.5, 10.25, EventTone::Deep),
                ev("API planning", "13:30 – 15:30", 13.5, 15.5, EventTone::Sky),
            ],
            2 => vec![
                ev("Lunch w/ Sam", "12:00 – 13:00", 12.0, 13.0, EventTone::Warm),
                ev("Kumo UI polish", "14:00 – 17:00", 14.0, 17.0, EventTone::Sky),
            ],
            3 => vec![
                ev("Standup", "09:30 – 10:15", 9.5, 10.25, EventTone::Deep),
                ev("Design review", "14:00 – 15:30", 14.0, 15.5, EventTone::Mint),
                ev("Dentist", "16:30 – 17:30", 16.5, 17.5, EventTone::Warm),
            ],
            4 => vec![
                ev("Sprint demo", "11:00 – 12:00", 11.0, 12.0, EventTone::Deep),
                ev("Code review", "14:30 – 16:30", 14.5, 16.5, EventTone::Sky),
            ],
            5 => vec![ev("Morning run", "09:00 – 10:30", 9.0, 10.5, EventTone::Mint)],
            _ => vec![ev("Weekly prep", "17:00 – 18:30", 17.0, 18.5, EventTone::Warm)],
        };

        columns.push(CalendarColumn {
            header: (*name).into(),
            subheader: fmt_dt(&day, "%-d"),
            is_current: is_today,
            events,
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
        let events = match idx {
            0 => vec![
                ev("Architecture kickoff", "Mon – Tue", 0.1, 1.9, EventTone::Sky),
                ev("Backend milestone", "Thu", 3.1, 3.9, EventTone::Deep),
            ],
            1 => vec![
                ev("UI prototype sprint", "Mon – Wed", 0.1, 2.9, EventTone::Mint),
                ev("Team offsite", "Fri", 4.1, 4.9, EventTone::Warm),
            ],
            2 => vec![
                ev("Calendar sync work", "Tue – Thu", 1.1, 3.9, EventTone::Sky),
                ev("Weekend hike", "Sat", 5.1, 5.9, EventTone::Mint),
            ],
            _ => vec![
                ev("Release prep", "Mon – Wed", 0.1, 2.9, EventTone::Deep),
                ev("Demo day", "Fri", 4.1, 4.9, EventTone::Warm),
            ],
        };

        columns.push(CalendarColumn {
            header: format!("Week {}", idx + 1),
            subheader: format!("{month_short} {range}"),
            is_current: same_month && idx == current_week_idx,
            events,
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
        let events = match idx {
            0 => vec![ev("Q1 Goals", "W1 – W2", 0.1, 1.9, EventTone::Sky)],
            2 => vec![ev("Alpha", "W2 – W3", 1.1, 2.9, EventTone::Deep)],
            4 => vec![ev("Conference", "W3", 2.1, 2.9, EventTone::Warm)],
            6 => vec![ev("Summer", "W1 – W3", 0.1, 2.8, EventTone::Mint)],
            8 => vec![ev("Beta", "W2 – W4", 1.1, 3.9, EventTone::Sky)],
            10 => vec![ev("Audit", "W1 – W2", 0.1, 1.8, EventTone::Deep)],
            11 => vec![
                ev("v1.0", "W2", 1.1, 1.9, EventTone::Mint),
                ev("Wrap-up", "W4", 3.1, 3.9, EventTone::Warm),
            ],
            _ => vec![],
        };

        columns.push(CalendarColumn {
            header: (*name).into(),
            subheader: format!("{year}"),
            is_current: same_year && idx == current_month_idx,
            events,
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

fn ev(title: &str, subtitle: &str, start: f64, end: f64, tone: EventTone) -> CalendarEvent {
    CalendarEvent {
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
