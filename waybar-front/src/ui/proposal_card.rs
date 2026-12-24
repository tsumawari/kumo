//! Reusable card representing a queued task or calendar event awaiting user
//! approval (Add = white button & white text, Cancel = black button).

use gtk::pango;
use gtk::prelude::*;

use crate::model::Proposal;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProposalAction {
    Accept,
    Reject,
}

pub struct ProposalCard {
    root: gtk::Box,
}

impl ProposalCard {
    pub fn new<F>(proposal: &Proposal, busy: bool, on_action: F) -> Self
    where
        F: Fn(u64, ProposalAction) + 'static,
    {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 8);
        root.add_css_class("proposal-card");

        // Header row: kind badge + title
        let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        header.set_valign(gtk::Align::Center);

        let kind = proposal.kind();
        let badge = gtk::Label::new(Some(kind.label()));
        badge.add_css_class("proposal-badge");
        badge.add_css_class(kind.css_class());

        let title = gtk::Label::builder()
            .label(proposal.title())
            .xalign(0.0)
            .hexpand(true)
            .max_width_chars(20)
            .ellipsize(pango::EllipsizeMode::End)
            .build();
        title.add_css_class("proposal-title");

        header.append(&badge);
        header.append(&title);

        let meta_text = proposal.meta();
        let meta = gtk::Label::builder()
            .label(&meta_text)
            .xalign(0.0)
            .max_width_chars(28)
            .ellipsize(pango::EllipsizeMode::End)
            .build();
        meta.add_css_class("proposal-meta");

        // Action row: Add (white button & text) + Cancel (black button)
        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        actions.add_css_class("proposal-actions");
        actions.set_homogeneous(true);

        let add_btn = gtk::Button::with_label(if busy { "Adding…" } else { "Add" });
        add_btn.add_css_class("proposal-btn");
        add_btn.add_css_class("proposal-btn-add");
        add_btn.set_sensitive(!busy);
        add_btn.set_cursor_from_name(Some("pointer"));

        let cancel_btn = gtk::Button::with_label("Cancel");
        cancel_btn.add_css_class("proposal-btn");
        cancel_btn.add_css_class("proposal-btn-cancel");
        cancel_btn.set_sensitive(!busy);
        cancel_btn.set_cursor_from_name(Some("pointer"));

        let id = proposal.id();
        let on_action = std::rc::Rc::new(on_action);
        {
            let cb = on_action.clone();
            add_btn.connect_clicked(move |_| cb(id, ProposalAction::Accept));
        }
        {
            let cb = on_action.clone();
            cancel_btn.connect_clicked(move |_| cb(id, ProposalAction::Reject));
        }

        actions.append(&add_btn);
        actions.append(&cancel_btn);

        root.append(&header);
        root.append(&meta);
        root.append(&actions);

        Self { root }
    }

    pub fn widget(&self) -> &gtk::Box {
        &self.root
    }
}
