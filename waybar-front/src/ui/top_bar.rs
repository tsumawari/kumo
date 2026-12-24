//! Shared top navigation bar reused across both Chat and Schedule pages.
//!
//! Layout:
//! - Left: pill-shaped `Chat | Schedule` toggle (`SegmentedToggle<Page>`)
//! - Right: placeholder Settings toggle button with a minimal popover

use gtk::prelude::*;

use crate::model::Page;
use crate::ui::segmented_toggle::SegmentedToggle;

pub struct TopBar {
    root: gtk::Box,
    _page_toggle: SegmentedToggle<Page>,
}

impl TopBar {
    pub fn new<F>(initial: Page, on_page_change: F) -> Self
    where
        F: Fn(Page) + 'static,
    {
        let root = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        root.add_css_class("top-bar");

        let page_toggle = SegmentedToggle::new(Page::ALL, initial, "page-toggle", on_page_change);
        root.append(page_toggle.widget());

        let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        root.append(&spacer);

        // Placeholder Settings toggle button (top right)
        let settings_popover = gtk::Popover::new();
        settings_popover.add_css_class("settings-popover");
        settings_popover.set_position(gtk::PositionType::Bottom);

        let pop_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
        pop_box.add_css_class("settings-popover-body");
        let heading = gtk::Label::builder()
            .label("Settings")
            .xalign(0.0)
            .build();
        heading.add_css_class("settings-title");
        let note = gtk::Label::builder()
            .label("Placeholder — settings options\nwill be added in a later iteration.")
            .xalign(0.0)
            .wrap(true)
            .build();
        note.add_css_class("settings-note");
        pop_box.append(&heading);
        pop_box.append(&note);
        settings_popover.set_child(Some(&pop_box));

        let settings_btn = gtk::MenuButton::builder()
            .icon_name("emblem-system-symbolic")
            .tooltip_text("Settings (placeholder)")
            .popover(&settings_popover)
            .build();
        settings_btn.add_css_class("settings-btn");
        settings_btn.set_cursor_from_name(Some("pointer"));
        root.append(&settings_btn);

        Self {
            root,
            _page_toggle: page_toggle,
        }
    }

    pub fn widget(&self) -> &gtk::Box {
        &self.root
    }
}
