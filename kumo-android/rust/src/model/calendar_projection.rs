//! Projects real `CalendarEvent` and `Task` deadline records onto the
//! view-agnostic `CalendarSpec` consumed by `CalendarGrid` for Daily, Weekly,
//! and Monthly views.
//!
//! Ported from `waybar-front/src/model/calendar_projection.rs`, replacing
//! `glib::DateTime` with `chrono::DateTime<FixedOffset>`.

use chrono::{DateTime, Datelike, FixedOffset, Timelike};

use super::{
    CalendarBlock, CalendarColumn, CalendarEvent, CalendarSpec, DeadlineMarker, PeriodCursor,
    ScheduleView, Task, now_local, weekday_zero_based,
};

/// Projects the schedule using the current local time.
pub fn project_schedule(
    events: &[CalendarEvent],
    tasks: &[Task],
    view: ScheduleView,
    cursor: PeriodCursor,
) -> CalendarSpec {
    project_schedule_at(events, tasks, view, cursor, now_local())
}

/// Deterministic variant: the caller supplies the "now" instant, which makes
/// the `now_marker` and current-period highlighting testable.
pub fn project_schedule_at(
    events: &[CalendarEvent],
    tasks: &[Task],
    view: ScheduleView,
    cursor: PeriodCursor,
    now: DateTime<FixedOffset>,
) -> CalendarSpec {
    match view {
        ScheduleView::Daily => project_daily_week(events, tasks, cursor, now),
        ScheduleView::Weekly => project_weekly_month(events, tasks, cursor, now),
        ScheduleView::Monthly => project_monthly_year(events, tasks, cursor, now),
    }
}

/// Daily view: 1 week (7 day columns), cut vertically into 24 hours.
fn project_daily_week(
    events: &[CalendarEvent],
    tasks: &[Task],
    cursor: PeriodCursor,
    now: DateTime<FixedOffset>,
) -> CalendarSpec {
    let anchor = cursor.anchor(ScheduleView::Daily, now);
    let days_from_monday = weekday_zero_based(&anchor);
    let monday = anchor
        .checked_sub_days(chrono::Days::new(days_from_monday as u64))
        .unwrap_or(anchor);
    let sunday = monday
        .checked_add_days(chrono::Days::new(6))
        .unwrap_or(monday);

    let period_label = format!(
        "{} – {}",
        fmt_dt(&monday, "%b %-d"),
        fmt_dt(&sunday, "%b %-d, %Y")
    );

    let day_names = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    let mut columns = Vec::with_capacity(7);

    for (idx, name) in day_names.iter().enumerate() {
        let day = monday
            .checked_add_days(chrono::Days::new(idx as u64))
            .unwrap_or(monday);
        let is_today = same_ymd(&day, &now);
        let now_marker = if is_today {
            Some(now.hour() as f64 + now.minute() as f64 / 60.0)
        } else {
            None
        };

        let blocks = events
            .iter()
            .filter(|ev| same_ymd(&ev.start(), &day))
            .map(|ev| {
                let start = ev.start().hour() as f64 + ev.start().minute() as f64 / 60.0;
                let end = if same_ymd(&ev.end(), &day) {
                    ev.end().hour() as f64 + ev.end().minute() as f64 / 60.0
                } else {
                    24.0
                };
                CalendarBlock {
                    event_id: ev.id(),
                    title: ev.title.clone(),
                    subtitle: format!("{} · P{}", ev.time_range_label(), ev.priority.get()),
                    start,
                    end: end.max(start + 0.35),
                    tone: ev.tone(),
                }
            })
            .collect();

        let deadlines = tasks
            .iter()
            .filter(|t| !t.finished && same_ymd(&t.deadline(), &day))
            .map(|t| DeadlineMarker {
                task_id: t.id(),
                title: t.title.clone(),
                unit_pos: t.deadline().hour() as f64 + t.deadline().minute() as f64 / 60.0,
                priority: t.priority.get(),
            })
            .collect();

        columns.push(CalendarColumn {
            title: (*name).to_string(),
            subtitle: fmt_dt(&day, "%-d"),
            is_current: is_today,
            now_marker,
            blocks,
            deadlines,
        });
    }

    let unit_labels = (0..24).map(|h| format!("{h:02}:00")).collect();

    CalendarSpec {
        view: ScheduleView::Daily,
        period_label,
        unit_labels,
        units_per_column: 24,
        row_height: 44.0,
        initial_scroll_unit: 7.0,
        columns,
    }
}

/// Weekly view: 4 weeks in 1 month (4 week columns), cut vertically into 7 days.
fn project_weekly_month(
    events: &[CalendarEvent],
    tasks: &[Task],
    cursor: PeriodCursor,
    now: DateTime<FixedOffset>,
) -> CalendarSpec {
    let anchor = cursor.anchor(ScheduleView::Weekly, now);
    let year = anchor.year();
    let month = anchor.month();
    let period_label = fmt_dt(&anchor, "%B %Y");
    let month_short = fmt_dt(&anchor, "%b");
    let same_month = year == now.year() && month == now.month();
    let current_week_idx = (((now.day() - 1) / 7).min(3)) as usize;

    let ranges = ["1 – 7", "8 – 14", "15 – 21", "22 – 28"];
    let mut columns = Vec::with_capacity(4);

    for (week_idx, range) in ranges.iter().enumerate() {
        let blocks = events
            .iter()
            .filter(|ev| {
                let start = ev.start();
                start.year() == year
                    && start.month() == month
                    && (((start.day() - 1) / 7).min(3)) as usize == week_idx
            })
            .map(|ev| {
                let start_day = weekday_zero_based(&ev.start()) as f64 + 0.08;
                let span_days = span_days(ev.start(), ev.end()).max(0.8);
                CalendarBlock {
                    event_id: ev.id(),
                    title: ev.title.clone(),
                    subtitle: format!("{} · P{}", ev.category, ev.priority.get()),
                    start: start_day,
                    end: (start_day + span_days).min(7.0),
                    tone: ev.tone(),
                }
            })
            .collect();

        let deadlines = tasks
            .iter()
            .filter(|t| {
                let deadline = t.deadline();
                !t.finished
                    && deadline.year() == year
                    && deadline.month() == month
                    && (((deadline.day() - 1) / 7).min(3)) as usize == week_idx
            })
            .map(|t| {
                let deadline = t.deadline();
                let day_frac = weekday_zero_based(&deadline) as f64
                    + (deadline.hour() as f64 + deadline.minute() as f64 / 60.0) / 24.0;
                DeadlineMarker {
                    task_id: t.id(),
                    title: t.title.clone(),
                    unit_pos: day_frac.clamp(0.05, 6.95),
                    priority: t.priority.get(),
                }
            })
            .collect();

        let now_marker = if same_month && week_idx == current_week_idx {
            Some(weekday_zero_based(&now) as f64 + 0.5)
        } else {
            None
        };

        columns.push(CalendarColumn {
            title: format!("Week {}", week_idx + 1),
            subtitle: format!("{month_short} {range}"),
            is_current: same_month && week_idx == current_week_idx,
            now_marker,
            blocks,
            deadlines,
        });
    }

    let unit_labels = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
        .into_iter()
        .map(String::from)
        .collect();

    CalendarSpec {
        view: ScheduleView::Weekly,
        period_label,
        unit_labels,
        units_per_column: 7,
        row_height: 62.0,
        initial_scroll_unit: 0.0,
        columns,
    }
}

/// Monthly view: 12 months in 1 year (12 month columns), cut vertically into 4 weeks.
fn project_monthly_year(
    events: &[CalendarEvent],
    tasks: &[Task],
    cursor: PeriodCursor,
    now: DateTime<FixedOffset>,
) -> CalendarSpec {
    let anchor = cursor.anchor(ScheduleView::Monthly, now);
    let year = anchor.year();
    let period_label = format!("{year}");
    let same_year = year == now.year();
    let current_month_idx = (now.month() - 1).clamp(0, 11) as usize;

    let months = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let mut columns = Vec::with_capacity(12);

    for (idx, name) in months.iter().enumerate() {
        let month_num = (idx + 1) as u32;
        let blocks = events
            .iter()
            .filter(|ev| {
                let start = ev.start();
                start.year() == year && start.month() == month_num
            })
            .map(|ev| {
                let start = ev.start();
                let start_week = ((start.day() - 1) as f64 / 7.5).clamp(0.0, 3.6);
                let span_weeks = (span_days(ev.start(), ev.end()) / 7.0).max(0.75);
                CalendarBlock {
                    event_id: ev.id(),
                    title: ev.title.clone(),
                    subtitle: ev.category.clone(),
                    start: start_week,
                    end: (start_week + span_weeks).min(4.0),
                    tone: ev.tone(),
                }
            })
            .collect();

        let deadlines = tasks
            .iter()
            .filter(|t| {
                let deadline = t.deadline();
                !t.finished && deadline.year() == year && deadline.month() == month_num
            })
            .map(|t| DeadlineMarker {
                task_id: t.id(),
                title: t.title.clone(),
                unit_pos: ((t.deadline().day() - 1) as f64 / 7.5).clamp(0.05, 3.95),
                priority: t.priority.get(),
            })
            .collect();

        let now_marker = if same_year && idx == current_month_idx {
            Some(((now.day() - 1) as f64 / 7.5).clamp(0.0, 3.95))
        } else {
            None
        };

        columns.push(CalendarColumn {
            title: (*name).to_string(),
            subtitle: format!("{year}"),
            is_current: same_year && idx == current_month_idx,
            now_marker,
            blocks,
            deadlines,
        });
    }

    let unit_labels = ["W1", "W2", "W3", "W4"]
        .into_iter()
        .map(String::from)
        .collect();

    CalendarSpec {
        view: ScheduleView::Monthly,
        period_label,
        unit_labels,
        units_per_column: 4,
        row_height: 105.0,
        initial_scroll_unit: 0.0,
        columns,
    }
}

fn fmt_dt(dt: &DateTime<FixedOffset>, pattern: &str) -> String {
    dt.format(pattern).to_string()
}

fn span_days(start: DateTime<FixedOffset>, end: DateTime<FixedOffset>) -> f64 {
    (end - start).num_seconds().max(0) as f64 / 86_400.0
}

fn same_ymd(a: &DateTime<FixedOffset>, b: &DateTime<FixedOffset>) -> bool {
    a.year() == b.year() && a.month() == b.month() && a.day() == b.day()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Datelike;

    fn cursor() -> PeriodCursor {
        PeriodCursor::default()
    }

    #[test]
    fn daily_is_seven_day_columns_cut_into_24_hours() {
        let now = now_local();
        let spec = project_schedule_at(&[], &[], ScheduleView::Daily, cursor(), now);
        assert_eq!(spec.columns.len(), 7);
        assert_eq!(spec.units_per_column, 24);
        assert_eq!(spec.unit_labels.len(), 24);
        assert_eq!(spec.unit_labels.first().map(String::as_str), Some("00:00"));
        assert_eq!(spec.unit_labels.last().map(String::as_str), Some("23:00"));
        assert!(spec.columns.iter().any(|c| c.is_current));
        assert!(spec.columns.iter().any(|c| c.now_marker.is_some()));
        assert!(!spec.period_label.is_empty());
    }

    #[test]
    fn weekly_is_four_week_columns_cut_into_seven_days() {
        let now = now_local();
        let spec = project_schedule_at(&[], &[], ScheduleView::Weekly, cursor(), now);
        assert_eq!(spec.columns.len(), 4);
        assert_eq!(spec.units_per_column, 7);
        assert_eq!(
            spec.unit_labels.first().map(String::as_str),
            Some("Mon")
        );
        assert_eq!(spec.columns[0].title, "Week 1");
        assert!(spec.columns.iter().any(|c| c.now_marker.is_some()));
    }

    #[test]
    fn monthly_is_twelve_month_columns_cut_into_four_weeks() {
        let now = now_local();
        let spec = project_schedule_at(&[], &[], ScheduleView::Monthly, cursor(), now);
        assert_eq!(spec.columns.len(), 12);
        assert_eq!(spec.units_per_column, 4);
        assert_eq!(spec.period_label, format!("{}", now.year()));
        assert_eq!(spec.unit_labels, vec!["W1", "W2", "W3", "W4"]);
        assert!(spec.columns.iter().any(|c| c.now_marker.is_some()));
    }
}
