//! Reusable pill-shaped segmented toggle widget.
//!
//! Used for both the shared top-left `Chat | Schedule` page switcher and the
//! Schedule page's centered `Daily | Weekly | Monthly` granularity switcher.

use gtk::prelude::*;
use std::cell::Cell;
use std::rc::Rc;

pub struct SegmentedToggle<T: Copy + PartialEq + 'static> {
    root: gtk::Box,
    buttons: Vec<(T, gtk::Button)>,
    active: Rc<Cell<T>>,
}

impl<T: Copy + PartialEq + 'static> SegmentedToggle<T> {
    pub fn new<F>(options: &[(T, &str)], initial: T, extra_class: &str, on_change: F) -> Self
    where
        F: Fn(T) + 'static,
    {
        let root = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        root.add_css_class("segmented-toggle");
        if !extra_class.is_empty() {
            root.add_css_class(extra_class);
        }

        let active = Rc::new(Cell::new(initial));
        let on_change = Rc::new(on_change);
        let mut buttons: Vec<(T, gtk::Button)> = Vec::with_capacity(options.len());

        for (idx, &(value, label)) in options.iter().enumerate() {
            if idx > 0 {
                let sep = gtk::Separator::new(gtk::Orientation::Vertical);
                sep.add_css_class("segmented-sep");
                root.append(&sep);
            }

            let btn = gtk::Button::with_label(label);
            btn.add_css_class("segmented-btn");
            if value == initial {
                btn.add_css_class("active");
            }
            btn.set_cursor_from_name(Some("pointer"));
            root.append(&btn);
            buttons.push((value, btn));
        }

        let all_buttons: Rc<Vec<(T, gtk::Button)>> = Rc::new(buttons.clone());
        for &(value, ref btn) in &buttons {
            let active = active.clone();
            let all_buttons = all_buttons.clone();
            let on_change = on_change.clone();
            btn.connect_clicked(move |_| {
                if active.get() == value {
                    return;
                }
                active.set(value);
                for &(item_val, ref item_btn) in all_buttons.iter() {
                    if item_val == value {
                        item_btn.add_css_class("active");
                    } else {
                        item_btn.remove_css_class("active");
                    }
                }
                on_change(value);
            });
        }

        Self {
            root,
            buttons,
            active,
        }
    }

    pub fn widget(&self) -> &gtk::Box {
        &self.root
    }

    #[allow(dead_code)]
    pub fn active(&self) -> T {
        self.active.get()
    }

    #[allow(dead_code)]
    pub fn set_active(&self, value: T) {
        self.active.set(value);
        for &(item_val, ref item_btn) in &self.buttons {
            if item_val == value {
                item_btn.add_css_class("active");
            } else {
                item_btn.remove_css_class("active");
            }
        }
    }
}
