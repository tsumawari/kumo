//! Chat page (2/3 left chat history + multiline input, 1/3 right logo + queue).
//!
//! Pending queue cards link directly to the Go backend API:
//! - `Add` on a Task  -> `ApiClient::add_task` (`POST /api/users/{id}/tasks`)
//! - `Add` on an Event -> `ApiClient::add_event` (`POST /api/users/{id}/events`)
//! - `Cancel` -> dismisses the card locally

use gtk::prelude::*;
use gtk::{gdk, gio, glib, pango};
use std::cell::Cell;
use std::rc::Rc;

use crate::api::{ApiClient, CreateEventRequest, CreateTaskRequest};
use crate::demo_data;
use crate::model::{ChatMessage, Proposal, Sender};
use crate::ui::logo::KumoLogo;
use crate::ui::proposal_card::ProposalAction;
use crate::ui::proposal_queue::ProposalQueue;

pub struct ChatPage {
    root: gtk::Grid,
    messages_box: gtk::Box,
    text_view: gtk::TextView,
    hint_label: gtk::Label,
    _queue: Rc<ProposalQueue>,
}

impl ChatPage {
    pub fn new<F>(
        api: ApiClient,
        active_user_id: Rc<Cell<Option<u64>>>,
        on_data_changed: F,
    ) -> Rc<Self>
    where
        F: Fn() + 'static,
    {
        // 3-column homogeneous grid: columns 0..2 = chat (2/3), column 2 = right sidebar (1/3)
        let root = gtk::Grid::new();
        root.add_css_class("chat-page");
        root.set_column_homogeneous(true);
        root.set_column_spacing(18);
        root.set_vexpand(true);
        root.set_hexpand(true);

        // ── Left 2/3: chat history + multiline text area ─────────────────────
        let left_col = gtk::Box::new(gtk::Orientation::Vertical, 12);
        left_col.add_css_class("chat-column");
        left_col.set_vexpand(true);
        left_col.set_hexpand(true);

        let messages_box = gtk::Box::new(gtk::Orientation::Vertical, 10);
        messages_box.add_css_class("chat-messages");
        messages_box.set_valign(gtk::Align::End);

        let history_scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&messages_box)
            .build();
        history_scroll.add_css_class("kumo-scroll");
        history_scroll.add_css_class("chat-history-frame");

        history_scroll.vadjustment().connect_changed(|adj| {
            let adj = adj.clone();
            glib::idle_add_local_once(move || adj.set_value(adj.upper() - adj.page_size()));
        });

        // Compact multiline input box so chat history above gets most of the height
        let input_frame = gtk::Box::new(gtk::Orientation::Vertical, 6);
        input_frame.add_css_class("chat-input-frame");
        input_frame.set_vexpand(false);
        input_frame.set_size_request(-1, 96);

        let text_view = gtk::TextView::builder()
            .wrap_mode(gtk::WrapMode::WordChar)
            .accepts_tab(false)
            .vexpand(true)
            .hexpand(true)
            .build();
        text_view.add_css_class("chat-textarea");

        let placeholder = gtk::Label::builder()
            .label("Message Kumo…  (Enter to send, Shift+Enter for new line)")
            .xalign(0.0)
            .yalign(0.0)
            .halign(gtk::Align::Start)
            .valign(gtk::Align::Start)
            .can_target(false)
            .build();
        placeholder.add_css_class("chat-placeholder");

        let input_scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&text_view)
            .build();
        input_scroll.add_css_class("kumo-scroll");

        let input_overlay = gtk::Overlay::new();
        input_overlay.set_vexpand(true);
        input_overlay.set_child(Some(&input_scroll));
        input_overlay.add_overlay(&placeholder);

        let input_footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        input_footer.add_css_class("chat-input-footer");
        let hint_label = gtk::Label::builder()
            .label("Connecting to backend…")
            .xalign(0.0)
            .hexpand(true)
            .build();
        hint_label.add_css_class("chat-input-hint");

        let send_btn = gtk::Button::with_label("Send");
        send_btn.add_css_class("chat-send-btn");
        send_btn.set_sensitive(false);
        send_btn.set_cursor_from_name(Some("pointer"));

        input_footer.append(&hint_label);
        input_footer.append(&send_btn);

        input_frame.append(&input_overlay);
        input_frame.append(&input_footer);

        left_col.append(&history_scroll);
        left_col.append(&input_frame);

        // ── Right 1/3: cloud logo + pending task/event proposal queue ────────
        let right_col = gtk::Box::new(gtk::Orientation::Vertical, 14);
        right_col.add_css_class("sidebar-column");
        right_col.set_vexpand(true);
        right_col.set_hexpand(true);

        let logo = KumoLogo::new(190, 132);
        right_col.append(logo.widget());

        let on_data_changed: Rc<dyn Fn()> = Rc::new(on_data_changed);
        let messages_for_queue = messages_box.clone();
        let queue = ProposalQueue::new(
            demo_data::initial_proposals(),
            move |queue, proposal, action| {
                let proposal_id = proposal.id();
                match action {
                    ProposalAction::Reject => {
                        queue.remove(proposal_id);
                        append_bubble(
                            &messages_for_queue,
                            &ChatMessage {
                                sender: Sender::Kumo,
                                body: format!(
                                    "Canceled {} \"{}\".",
                                    proposal.kind().label().to_lowercase(),
                                    proposal.title()
                                ),
                                timestamp: current_hhmm(),
                            },
                        );
                    }
                    ProposalAction::Accept => {
                        queue.set_busy(proposal_id, true);
                        let api = api.clone();
                        let user_cell = active_user_id.clone();
                        let cached_uid = user_cell.get();
                        let messages = messages_for_queue.clone();
                        let on_changed = on_data_changed.clone();

                        glib::spawn_future_local(async move {
                            let outcome = gio::spawn_blocking(move || {
                                let uid = match cached_uid {
                                    Some(id) => id,
                                    None => api.ensure_default_user()?.id,
                                };
                                let reply = match &proposal {
                                    Proposal::Task(task) => {
                                        let saved =
                                            api.add_task(uid, &CreateTaskRequest::from(task))?;
                                        format!("Added task \"{}\" (#{}).", saved.title, saved.id)
                                    }
                                    Proposal::Event(ev) => {
                                        let saved =
                                            api.add_event(uid, &CreateEventRequest::from(ev))?;
                                        format!(
                                            "Added event \"{}\" to your schedule (#{}).",
                                            saved.title, saved.id
                                        )
                                    }
                                };
                                Ok::<(u64, String), crate::api::ApiError>((uid, reply))
                            })
                            .await;

                            let body = match outcome {
                                Ok(Ok((uid, text))) => {
                                    user_cell.set(Some(uid));
                                    queue.remove(proposal_id);
                                    on_changed();
                                    text
                                }
                                Ok(Err(err)) => {
                                    queue.set_busy(proposal_id, false);
                                    format!("Could not save to backend: {err}")
                                }
                                Err(_) => {
                                    queue.set_busy(proposal_id, false);
                                    "Could not save to backend (worker error).".into()
                                }
                            };
                            append_bubble(
                                &messages,
                                &ChatMessage {
                                    sender: Sender::Kumo,
                                    body,
                                    timestamp: current_hhmm(),
                                },
                            );
                        });
                    }
                }
            },
        );
        right_col.append(queue.widget());

        root.attach(&left_col, 0, 0, 2, 1);
        root.attach(&right_col, 2, 0, 1, 1);

        let page = Rc::new(Self {
            root,
            messages_box,
            text_view,
            hint_label,
            _queue: queue,
        });

        for msg in demo_data::initial_messages() {
            append_bubble(&page.messages_box, &msg);
        }

        {
            let ph = placeholder.clone();
            let sb = send_btn.clone();
            page.text_view.buffer().connect_changed(move |buf| {
                let text = buf.text(&buf.start_iter(), &buf.end_iter(), false);
                ph.set_visible(text.is_empty());
                sb.set_sensitive(!text.trim().is_empty());
            });
        }

        {
            let p = page.clone();
            send_btn.connect_clicked(move |_| p.submit());
        }

        {
            let keys = gtk::EventControllerKey::new();
            let p = page.clone();
            keys.connect_key_pressed(move |_, key, _, mods| {
                let is_enter = matches!(key, gdk::Key::Return | gdk::Key::KP_Enter);
                if is_enter && !mods.contains(gdk::ModifierType::SHIFT_MASK) {
                    p.submit();
                    glib::Propagation::Stop
                } else {
                    glib::Propagation::Proceed
                }
            });
            page.text_view.add_controller(keys);
        }

        page
    }

    pub fn widget(&self) -> &gtk::Grid {
        &self.root
    }

    pub fn focus_input(&self) {
        self.text_view.grab_focus();
    }

    pub fn set_status_hint(&self, text: &str) {
        self.hint_label.set_label(text);
    }

    fn submit(&self) {
        let buf = self.text_view.buffer();
        let text = buf.text(&buf.start_iter(), &buf.end_iter(), false);
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        let user_msg = ChatMessage {
            sender: Sender::User,
            body: trimmed.to_string(),
            timestamp: current_hhmm(),
        };
        buf.set_text("");
        append_bubble(&self.messages_box, &user_msg);

        let reply = ChatMessage {
            sender: Sender::Kumo,
            body: demo_data::placeholder_reply(trimmed),
            timestamp: current_hhmm(),
        };
        append_bubble(&self.messages_box, &reply);
    }
}

fn append_bubble(container: &gtk::Box, msg: &ChatMessage) {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 3);
    row.add_css_class("bubble-row");
    row.set_halign(match msg.sender {
        Sender::User => gtk::Align::End,
        Sender::Kumo => gtk::Align::Start,
    });

    let bubble = gtk::Label::builder()
        .label(&msg.body)
        .wrap(true)
        .wrap_mode(pango::WrapMode::WordChar)
        .max_width_chars(48)
        .xalign(0.0)
        .selectable(true)
        .build();
    bubble.add_css_class("bubble");
    bubble.add_css_class(match msg.sender {
        Sender::User => "bubble-user",
        Sender::Kumo => "bubble-kumo",
    });

    let meta = gtk::Label::builder()
        .label(format!(
            "{} · {}",
            match msg.sender {
                Sender::User => "You",
                Sender::Kumo => "Kumo",
            },
            msg.timestamp
        ))
        .xalign(match msg.sender {
            Sender::User => 1.0,
            Sender::Kumo => 0.0,
        })
        .build();
    meta.add_css_class("bubble-meta");

    row.append(&bubble);
    row.append(&meta);
    container.append(&row);
}

fn current_hhmm() -> String {
    glib::DateTime::now_local()
        .and_then(|d| d.format("%H:%M"))
        .map(|s| s.to_string())
        .unwrap_or_default()
}
