//! Shared top navigation bar reused across both Chat and Schedule pages.
//!
//! Layout:
//! - Left: pill-shaped `Chat | Schedule` toggle (`SegmentedToggle<Page>`)
//! - Right: Settings popover letting the user describe their personality &
//!   priorities so Kumo can infer task priority, enjoyment, and category.

use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

use crate::model::Page;
use crate::profile::UserProfile;
use crate::ui::segmented_toggle::SegmentedToggle;

pub struct TopBar {
    root: gtk::Box,
    _page_toggle: SegmentedToggle<Page>,
}

impl TopBar {
    pub fn new<F>(
        initial: Page,
        profile: Rc<RefCell<UserProfile>>,
        integrations_status: String,
        on_page_change: F,
    ) -> Self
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

        let settings_popover = gtk::Popover::new();
        settings_popover.add_css_class("settings-popover");
        settings_popover.set_position(gtk::PositionType::Bottom);

        let pop_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
        pop_box.add_css_class("settings-popover-body");
        pop_box.set_size_request(320, -1);

        let heading = gtk::Label::builder()
            .label("Kumo Profile & Context")
            .xalign(0.0)
            .build();
        heading.add_css_class("settings-title");

        let note = gtk::Label::builder()
            .label("Describe your priorities and personality so Kumo can infer task priority (1–10) and enjoyment (1–10):")
            .xalign(0.0)
            .wrap(true)
            .max_width_chars(38)
            .build();
        note.add_css_class("settings-note");

        let bio_view = gtk::TextView::builder()
            .wrap_mode(gtk::WrapMode::WordChar)
            .accepts_tab(false)
            .build();
        bio_view.add_css_class("settings-bio");
        bio_view.buffer().set_text(&profile.borrow().description);

        let bio_scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .min_content_height(96)
            .max_content_height(140)
            .child(&bio_view)
            .build();
        bio_scroll.add_css_class("settings-bio-scroll");

        let footer_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let save_status = gtk::Label::builder()
            .label("")
            .xalign(0.0)
            .hexpand(true)
            .build();
        save_status.add_css_class("settings-status");

        let save_btn = gtk::Button::with_label("Save");
        save_btn.add_css_class("chat-send-btn");
        save_btn.set_cursor_from_name(Some("pointer"));
        {
            let profile = profile.clone();
            let bio_view = bio_view.clone();
            let save_status = save_status.clone();
            save_btn.connect_clicked(move |_| {
                let buf = bio_view.buffer();
                let desc = buf
                    .text(&buf.start_iter(), &buf.end_iter(), false)
                    .trim()
                    .to_string();
                let updated = UserProfile { description: desc };
                match updated.save() {
                    Ok(()) => {
                        *profile.borrow_mut() = updated;
                        save_status.set_label("Saved to ~/.config/kumo/profile.json");
                    }
                    Err(err) => {
                        save_status.set_label(&format!("Save failed: {err}"));
                    }
                }
            });
        }

        footer_row.append(&save_status);
        footer_row.append(&save_btn);

        let integrations_label = gtk::Label::builder()
            .label(&integrations_status)
            .xalign(0.0)
            .wrap(true)
            .max_width_chars(38)
            .build();
        integrations_label.add_css_class("settings-integrations");

        pop_box.append(&heading);
        pop_box.append(&note);
        pop_box.append(&bio_scroll);
        pop_box.append(&footer_row);
        pop_box.append(&integrations_label);
        settings_popover.set_child(Some(&pop_box));

        let settings_btn = gtk::MenuButton::builder()
            .icon_name("emblem-system-symbolic")
            .tooltip_text("Kumo Profile & Settings")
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
