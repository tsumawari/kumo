//! Projects real `CalendarEvent` and `Task` deadline records onto the
//! view-agnostic `CalendarSpec` consumed by `CalendarGrid` for Daily, Weekly,
//! and Monthly views.

use gtk::glib;

use crate::model::{
    CalendarBlock, CalendarColumn, CalendarEvent, CalendarSpec, DeadlineMarker, PeriodCursor,
    ScheduleView, Task,
};

pub fn project_schedule(
    events: &[CalendarEvent],
    tasks: &[Task],
    view: ScheduleView,
    cursor: PeriodCursor,
) -> CalendarSpec {
    match view {
        ScheduleView::Daily => project_daily_week(events, tasks, cursor),
        ScheduleView::Weekly => project_weekly_month(events, tasks, cursor),
        ScheduleView::Monthly => project_monthly_year(events, tasks, cursor),
    }
}

/// Daily view: 1 week (7 day columns), cut vertically into 24 hours.
fn project_daily_week(
    events: &[CalendarEvent],
    tasks: &[Task],
    cursor: PeriodCursor,
) -> CalendarSpec {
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

        let blocks = events
            .iter()
            .filter(|ev| same_ymd(&ev.start, &day))
            .map(|ev| {
                let start = ev.start.hour() as f64 + ev.start.minute() as f64 / 60.0;
                let end = if same_ymd(&ev.end, &day) {
                    ev.end.hour() as f64 + ev.end.minute() as f64 / 60.0
                } else {
                    24.0
                };
                CalendarBlock {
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
            .filter(|t| !t.finished && same_ymd(&t.deadline, &day))
            .map(|t| DeadlineMarker {
                title: t.title.clone(),
                unit_pos: t.deadline.hour() as f64 + t.deadline.minute() as f64 / 60.0,
                priority: t.priority.get(),
            })
            .collect();

        columns.push(CalendarColumn {
            header: (*name).into(),
            subheader: fmt_dt(&day, "%-d"),
            is_current: is_today,
            blocks,
            deadlines,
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

/// Weekly view: 4 weeks in 1 month (4 week columns), cut vertically into 7 days.
fn project_weekly_month(
    events: &[CalendarEvent],
    tasks: &[Task],
    cursor: PeriodCursor,
) -> CalendarSpec {
    let today = glib::DateTime::now_local().expect("local time");
    let anchor = cursor.anchor(ScheduleView::Weekly);
    let year = anchor.year();
    let month = anchor.month();
    let period_label = fmt_dt(&anchor, "%B %Y");
    let month_short = fmt_dt(&anchor, "%b");
    let same_month = year == today.year() && month == today.month();
    let current_week_idx = ((today.day_of_month() - 1) / 7).min(3) as usize;

    let ranges = ["1 – 7", "8 – 14", "15 – 21", "22 – 28"];
    let mut columns = Vec::with_capacity(4);

    for (week_idx, range) in ranges.iter().enumerate() {
        let blocks = events
            .iter()
            .filter(|ev| {
                ev.start.year() == year
                    && ev.start.month() == month
                    && ((ev.start.day_of_month() - 1) / 7).min(3) as usize == week_idx
            })
            .map(|ev| {
                let start_day = (ev.start.day_of_week() - 1) as f64 + 0.08;
                let span_days =
                    ((ev.end.to_unix() - ev.start.to_unix()).max(0) as f64 / 86_400.0).max(0.8);
                CalendarBlock {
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
                !t.finished
                    && t.deadline.year() == year
                    && t.deadline.month() == month
                    && ((t.deadline.day_of_month() - 1) / 7).min(3) as usize == week_idx
            })
            .map(|t| {
                let day_frac = (t.deadline.day_of_week() - 1) as f64
                    + (t.deadline.hour() as f64 + t.deadline.minute() as f64 / 60.0) / 24.0;
                DeadlineMarker {
                    title: t.title.clone(),
                    unit_pos: day_frac.clamp(0.05, 6.95),
                    priority: t.priority.get(),
                }
            })
            .collect();

        columns.push(CalendarColumn {
            header: format!("Week {}", week_idx + 1),
            subheader: format!("{month_short} {range}"),
            is_current: same_month && week_idx == current_week_idx,
            blocks,
            deadlines,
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

/// Monthly view: 12 months in 1 year (12 month columns), cut vertically into 4 weeks.
fn project_monthly_year(
    events: &[CalendarEvent],
    tasks: &[Task],
    cursor: PeriodCursor,
) -> CalendarSpec {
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
        let month_num = (idx + 1) as i32;
        let blocks = events
            .iter()
            .filter(|ev| ev.start.year() == year && ev.start.month() == month_num)
            .map(|ev| {
                let start_week = ((ev.start.day_of_month() - 1) as f64 / 7.5).clamp(0.0, 3.6);
                let span_weeks =
                    ((ev.end.to_unix() - ev.start.to_unix()).max(0) as f64 / (7.0 * 86_400.0))
                        .max(0.75);
                CalendarBlock {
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
            .filter(|t| !t.finished && t.deadline.year() == year && t.deadline.month() == month_num)
            .map(|t| DeadlineMarker {
                title: t.title.clone(),
                unit_pos: ((t.deadline.day_of_month() - 1) as f64 / 7.5).clamp(0.05, 3.95),
                priority: t.priority.get(),
            })
            .collect();

        columns.push(CalendarColumn {
            header: (*name).into(),
            subheader: format!("{year}"),
            is_current: same_year && idx == current_month_idx,
            blocks,
            deadlines,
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

fn fmt_dt(dt: &glib::DateTime, pattern: &str) -> String {
    dt.format(pattern)
        .map(|s| s.to_string())
        .unwrap_or_default()
}

fn same_ymd(a: &glib::DateTime, b: &glib::DateTime) -> bool {
    a.year() == b.year() && a.month() == b.month() && a.day_of_month() == b.day_of_month()
}
