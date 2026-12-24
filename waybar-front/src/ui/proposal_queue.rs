//! Scrollable queue of pending task/schedule proposals under the Kumo logo.

use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

use crate::model::Proposal;
use crate::ui::proposal_card::{ProposalAction, ProposalCard};

pub struct ProposalQueue {
    root: gtk::Box,
    list: gtk::Box,
    count_label: gtk::Label,
    empty_label: gtk::Label,
    items: Rc<RefCell<Vec<Proposal>>>,
}

impl ProposalQueue {
    pub fn new<F>(initial: Vec<Proposal>, on_decision: F) -> Rc<Self>
    where
        F: Fn(Proposal, ProposalAction) + 'static,
    {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 8);
        root.add_css_class("proposal-queue");
        root.set_vexpand(true);

        let header = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        header.add_css_class("queue-header");

        let title = gtk::Label::builder()
            .label("Pending Queue")
            .xalign(0.0)
            .hexpand(true)
            .build();
        title.add_css_class("queue-title");

        let count_label = gtk::Label::new(None);
        count_label.add_css_class("queue-count");

        header.append(&title);
        header.append(&count_label);

        let list = gtk::Box::new(gtk::Orientation::Vertical, 10);
        list.add_css_class("queue-list");

        let empty_label = gtk::Label::builder()
            .label("No pending tasks or events")
            .halign(gtk::Align::Center)
            .valign(gtk::Align::Center)
            .vexpand(true)
            .build();
        empty_label.add_css_class("queue-empty");

        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&list)
            .build();
        scroller.add_css_class("kumo-scroll");

        root.append(&header);
        root.append(&scroller);

        let queue = Rc::new(Self {
            root,
            list,
            count_label,
            empty_label,
            items: Rc::new(RefCell::new(initial)),
        });

        let on_decision: Rc<dyn Fn(Proposal, ProposalAction)> = Rc::new(on_decision);
        queue.render(on_decision);
        queue
    }

    pub fn widget(&self) -> &gtk::Box {
        &self.root
    }

    fn render(self: &Rc<Self>, on_decision: Rc<dyn Fn(Proposal, ProposalAction)>) {
        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }

        let items = self.items.borrow().clone();
        self.count_label.set_label(&items.len().to_string());

        if items.is_empty() {
            self.list.append(&self.empty_label);
            return;
        }

        for item in &items {
            let queue = self.clone();
            let cb = on_decision.clone();
            let card = ProposalCard::new(item, move |id, action| {
                let removed = {
                    let mut list = queue.items.borrow_mut();
                    list.iter()
                        .position(|p| p.id() == id)
                        .map(|idx| list.remove(idx))
                };
                if let Some(proposal) = removed {
                    cb(proposal, action);
                    queue.render(cb.clone());
                }
            });
            self.list.append(card.widget());
        }
    }
}
