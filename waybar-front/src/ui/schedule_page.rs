//! Schedule page:
//! - Centered `Daily | Weekly | Monthly` toggle (reusing `SegmentedToggle`)
//! - Period navigation bar (`<`, period label, `>`, `Today`)
//! - Reusable `CalendarGrid` showing live backend `CalendarEvent`s (or demo data offline)

use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::demo_data;
use crate::model::{CalendarEvent, PeriodCursor, ScheduleView, Task, calendar_projection};
use crate::ui::calendar_grid::CalendarGrid;
use crate::ui::segmented_toggle::SegmentedToggle;

pub struct SchedulePage {
    root: gtk::Box,
    backend_data: Rc<RefCell<Option<(Vec<CalendarEvent>, Vec<Task>)>>>,
    refresh: Rc<dyn Fn()>,
    _view_toggle: SegmentedToggle<ScheduleView>,
}

impl SchedulePage {
    pub fn new() -> Rc<Self> {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
        root.add_css_class("schedule-page");
        root.set_vexpand(true);
        root.set_hexpand(true);

        let view_state = Rc::new(Cell::new(ScheduleView::Daily));
        let cursor_state = Rc::new(Cell::new(PeriodCursor::current()));
        let backend_data: Rc<RefCell<Option<(Vec<CalendarEvent>, Vec<Task>)>>> =
            Rc::new(RefCell::new(None));

        let initial_spec = demo_data::build_calendar(view_state.get(), cursor_state.get());
        let period_label = gtk::Label::new(Some(&initial_spec.period_label));
        period_label.add_css_class("schedule-period-label");

        let grid = CalendarGrid::new(initial_spec);

        let refresh: Rc<dyn Fn()> = {
            let view_state = view_state.clone();
            let cursor_state = cursor_state.clone();
            let backend_data = backend_data.clone();
            let period_label = period_label.clone();
            let grid = grid.clone();
            Rc::new(move || {
                let view = view_state.get();
                let cursor = cursor_state.get();
                let spec = match backend_data.borrow().as_ref() {
                    Some((events, tasks)) if !events.is_empty() || !tasks.is_empty() => {
                        calendar_projection::project_schedule(events, tasks, view, cursor)
                    }
                    _ => demo_data::build_calendar(view, cursor),
                };
                period_label.set_label(&spec.period_label);
                grid.set_spec(spec);
            })
        };

        let controls = gtk::CenterBox::new();
        controls.add_css_class("schedule-controls");

        let view_toggle = {
            let view_state = view_state.clone();
            let cursor_state = cursor_state.clone();
            let refresh = refresh.clone();
            SegmentedToggle::new(
                ScheduleView::ALL,
                ScheduleView::Daily,
                "view-toggle",
                move |view| {
                    view_state.set(view);
                    cursor_state.set(PeriodCursor::current());
                    refresh();
                },
            )
        };
        controls.set_center_widget(Some(view_toggle.widget()));

        let nav = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        nav.add_css_class("schedule-nav");
        nav.set_valign(gtk::Align::Center);

        let prev_btn = nav_button("‹", "Previous period");
        let next_btn = nav_button("›", "Next period");
        let today_btn = gtk::Button::with_label("Today");
        today_btn.add_css_class("schedule-today-btn");
        today_btn.set_cursor_from_name(Some("pointer"));

        {
            let cursor_state = cursor_state.clone();
            let refresh = refresh.clone();
            prev_btn.connect_clicked(move |_| {
                let mut c = cursor_state.get();
                c.step(-1);
                cursor_state.set(c);
                refresh();
            });
        }
        {
            let cursor_state = cursor_state.clone();
            let refresh = refresh.clone();
            next_btn.connect_clicked(move |_| {
                let mut c = cursor_state.get();
                c.step(1);
                cursor_state.set(c);
                refresh();
            });
        }
        {
            let cursor_state = cursor_state.clone();
            let refresh = refresh.clone();
            today_btn.connect_clicked(move |_| {
                let mut c = cursor_state.get();
                c.reset();
                cursor_state.set(c);
                refresh();
            });
        }

        nav.append(&prev_btn);
        nav.append(&period_label);
        nav.append(&next_btn);
        nav.append(&today_btn);
        controls.set_end_widget(Some(&nav));

        root.append(&controls);
        root.append(grid.widget());

        Rc::new(Self {
            root,
            backend_data,
            refresh,
            _view_toggle: view_toggle,
        })
    }

    pub fn widget(&self) -> &gtk::Box {
        &self.root
    }

    /// Replaces the displayed calendar events & task deadlines with live backend data.
    pub fn set_schedule_data(&self, events: Vec<CalendarEvent>, tasks: Vec<Task>) {
        *self.backend_data.borrow_mut() = Some((events, tasks));
        (self.refresh)();
    }

    /// Updates only the displayed calendar events (used by live `/ws/events` pushes)
    /// while preserving any already-loaded task deadline markers.
    pub fn update_events(&self, events: Vec<CalendarEvent>) {
        {
            let mut slot = self.backend_data.borrow_mut();
            let existing_tasks = slot
                .as_ref()
                .map(|(_, tasks)| tasks.clone())
                .unwrap_or_default();
            *slot = Some((events, existing_tasks));
        }
        (self.refresh)();
    }
}

fn nav_button(label: &str, tooltip: &str) -> gtk::Button {
    let btn = gtk::Button::with_label(label);
    btn.add_css_class("schedule-nav-btn");
    btn.set_tooltip_text(Some(tooltip));
    btn.set_cursor_from_name(Some("pointer"));
    btn
}
