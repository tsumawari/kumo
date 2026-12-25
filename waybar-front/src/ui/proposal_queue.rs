//! Scrollable queue of pending task/schedule proposals under the Kumo logo.
//!
//! Supports marking an item busy while an async backend API call is in flight,
//! removing it once persisted (or canceled), and re-enabling it on failure.

use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

use crate::model::Proposal;
use crate::ui::proposal_card::{ProposalAction, ProposalCard};

type DecisionCb = Rc<dyn Fn(Rc<ProposalQueue>, Proposal, ProposalAction)>;

pub struct ProposalQueue {
    root: gtk::Box,
    list: gtk::Box,
    count_label: gtk::Label,
    empty_label: gtk::Label,
    items: RefCell<Vec<Proposal>>,
    busy_ids: RefCell<HashSet<u64>>,
    next_id: Cell<u64>,
    on_decision: DecisionCb,
}

impl ProposalQueue {
    pub fn new<F>(initial: Vec<Proposal>, on_decision: F) -> Rc<Self>
    where
        F: Fn(Rc<ProposalQueue>, Proposal, ProposalAction) + 'static,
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

        let max_existing = initial.iter().map(Proposal::id).max().unwrap_or(0);
        let queue = Rc::new(Self {
            root,
            list,
            count_label,
            empty_label,
            items: RefCell::new(initial),
            busy_ids: RefCell::new(HashSet::new()),
            next_id: Cell::new(max_existing + 1),
            on_decision: Rc::new(on_decision),
        });

        queue.render();
        queue
    }

    pub fn widget(&self) -> &gtk::Box {
        &self.root
    }

    /// Appends a new session proposal with a unique local queue ID and redraws.
    pub fn push(self: &Rc<Self>, mut proposal: Proposal) {
        let id = self.next_id.get();
        self.next_id.set(id + 1);
        proposal.set_id(id);
        self.items.borrow_mut().push(proposal);
        self.render();
    }

    /// Marks an item as in-flight (or clears its busy state on error) and redraws.
    pub fn set_busy(self: &Rc<Self>, id: u64, busy: bool) {
        {
            let mut set = self.busy_ids.borrow_mut();
            if busy {
                set.insert(id);
            } else {
                set.remove(&id);
            }
        }
        self.render();
    }

    /// Removes a proposal from the queue (after successful API save or cancellation).
    pub fn remove(self: &Rc<Self>, id: u64) {
        self.busy_ids.borrow_mut().remove(&id);
        self.items.borrow_mut().retain(|p| p.id() != id);
        self.render();
    }

    fn render(self: &Rc<Self>) {
        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }

        let items = self.items.borrow().clone();
        let busy_ids = self.busy_ids.borrow().clone();
        self.count_label.set_label(&items.len().to_string());

        if items.is_empty() {
            self.list.append(&self.empty_label);
            return;
        }

        for item in &items {
            let queue = self.clone();
            let proposal = item.clone();
            let is_busy = busy_ids.contains(&item.id());
            let card = ProposalCard::new(item, is_busy, move |_id, action| {
                (queue.on_decision)(queue.clone(), proposal.clone(), action);
            });
            self.list.append(card.widget());
        }
    }
}
