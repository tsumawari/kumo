//! Shared top navigation bar reused across Chat, Schedule, and Settings pages.
//!
//! Layout:
//! - Left: pill-shaped `Chat | Schedule` toggle (`SegmentedToggle<Page>`)
//! - Right: `Settings` toggle button opening the full `SettingsPage`

use gtk::prelude::*;
use std::rc::Rc;

use crate::model::Page;
use crate::ui::segmented_toggle::SegmentedToggle;

pub struct TopBar {
    root: gtk::Box,
    settings_btn: gtk::ToggleButton,
    _page_toggle: SegmentedToggle<Page>,
}

impl TopBar {
    pub fn new<F, S>(initial: Page, on_page_change: F, on_settings_toggle: S) -> Self
    where
        F: Fn(Page) + 'static,
        S: Fn(bool) + 'static,
    {
        let root = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        root.add_css_class("top-bar");

        let settings_btn = gtk::ToggleButton::builder()
            .icon_name("emblem-system-symbolic")
            .tooltip_text("Kumo Settings (Prompt, Context & Weights)")
            .build();
        settings_btn.add_css_class("settings-toggle-btn");
        settings_btn.set_cursor_from_name(Some("pointer"));

        let on_settings_toggle = Rc::new(on_settings_toggle);
        let settings_btn_for_page = settings_btn.clone();
        let page_toggle = SegmentedToggle::new(Page::ALL, initial, "page-toggle", move |page| {
            if settings_btn_for_page.is_active() {
                settings_btn_for_page.set_active(false);
            }
            on_page_change(page);
        });
        root.append(page_toggle.widget());

        let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        root.append(&spacer);

        {
            let cb = on_settings_toggle.clone();
            settings_btn.connect_toggled(move |btn| {
                cb(btn.is_active());
            });
        }
        root.append(&settings_btn);

        Self {
            root,
            settings_btn,
            _page_toggle: page_toggle,
        }
    }

    pub fn widget(&self) -> &gtk::Box {
        &self.root
    }

    #[allow(dead_code)]
    pub fn set_settings_active(&self, active: bool) {
        self.settings_btn.set_active(active);
    }
}
