//! Chat page (2/3 left chat history + PDF import + multiline input, 1/3 right logo + queue).
//!
//! - Connects to local Basalt (`gemma4-26b`) via `KumoAgent` (OpenAI tool calling).
//! - Tool calls (`create_task`, `create_calendar_event`, `delete_calendar_event`)
//!   push items into the session-only `ProposalQueue` on the right.
//! - Clicking `Add` / `Accept` persists or deletes against the Go backend API;
//!   clicking `Cancel` dismisses the card locally.
//! - Importing a PDF parses its text via `pdf::ParsedPdf` and injects it silently
//!   into Kumo's context on send.

use gtk::prelude::*;
use gtk::{gdk, gio, glib, pango};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;

use crate::api::{ApiClient, CreateEventRequest, CreateTaskRequest};
use crate::context::{ContextFeed, ContextSnapshot};
use crate::llm::{ChatTurnMessage, KumoAgent, StreamEvent};
use crate::model::{ChatMessage, Proposal, Sender};
use crate::pdf::ParsedPdf;
use crate::profile::UserProfile;
use crate::ui::logo::KumoLogo;
use crate::ui::proposal_card::ProposalAction;
use crate::ui::proposal_queue::ProposalQueue;

pub struct ChatPage {
    root: gtk::Grid,
    messages_box: gtk::Box,
    text_view: gtk::TextView,
    hint_label: gtk::Label,
    send_btn: gtk::Button,
    pdf_chips_box: gtk::Box,
    queue: Rc<ProposalQueue>,
    api: ApiClient,
    active_user_id: Rc<Cell<Option<u64>>>,
    agent: KumoAgent,
    profile: Rc<RefCell<UserProfile>>,
    latest_snapshot: Rc<RefCell<Option<ContextSnapshot>>>,
    history: Rc<RefCell<Vec<ChatTurnMessage>>>,
    attached_pdfs: Rc<RefCell<Vec<ParsedPdf>>>,
    llm_busy: Rc<Cell<bool>>,
    sync_in_flight: Rc<Cell<bool>>,
    suppress_autohide: Rc<Cell<bool>>,
}

impl ChatPage {
    pub fn new<F>(
        api: ApiClient,
        active_user_id: Rc<Cell<Option<u64>>>,
        agent: KumoAgent,
        profile: Rc<RefCell<UserProfile>>,
        suppress_autohide: Rc<Cell<bool>>,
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

        // ── Left 2/3: chat history + PDF chips + multiline text area ─────────
        let left_col = gtk::Box::new(gtk::Orientation::Vertical, 10);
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

        let pdf_chips_box = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        pdf_chips_box.add_css_class("pdf-chips");
        pdf_chips_box.set_visible(false);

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

        let attach_btn = gtk::Button::with_label("+ PDF");
        attach_btn.add_css_class("chat-attach-btn");
        attach_btn.set_tooltip_text(Some("Import a PDF file into Kumo's context"));
        attach_btn.set_cursor_from_name(Some("pointer"));

        let hint_label = gtk::Label::builder()
            .label("Connecting to backend…")
            .xalign(0.0)
            .hexpand(true)
            .ellipsize(pango::EllipsizeMode::End)
            .build();
        hint_label.add_css_class("chat-input-hint");

        let send_btn = gtk::Button::with_label("Send");
        send_btn.add_css_class("chat-send-btn");
        send_btn.set_sensitive(false);
        send_btn.set_cursor_from_name(Some("pointer"));

        input_footer.append(&attach_btn);
        input_footer.append(&hint_label);
        input_footer.append(&send_btn);

        input_frame.append(&input_overlay);
        input_frame.append(&input_footer);

        left_col.append(&history_scroll);
        left_col.append(&pdf_chips_box);
        left_col.append(&input_frame);

        // ── Right 1/3: cloud logo + session pending queue ────────────────────
        let right_col = gtk::Box::new(gtk::Orientation::Vertical, 14);
        right_col.add_css_class("sidebar-column");
        right_col.set_vexpand(true);
        right_col.set_hexpand(true);

        let logo = KumoLogo::new(190, 132);
        right_col.append(logo.widget());

        let on_data_changed: Rc<dyn Fn()> = Rc::new(on_data_changed);
        let messages_for_queue = messages_box.clone();
        let api_for_queue = api.clone();
        let uid_for_queue = active_user_id.clone();

        let queue = ProposalQueue::new(Vec::new(), move |queue, proposal, action| {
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
                    let api = api_for_queue.clone();
                    let user_cell = uid_for_queue.clone();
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
                                Proposal::DeleteEvent { event, .. } => {
                                    api.delete_event(uid, event.id)?;
                                    format!(
                                        "Deleted calendar event \"{}\" (#{}).",
                                        event.title, event.id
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
                                format!("Could not apply change on backend: {err}")
                            }
                            Err(_) => {
                                queue.set_busy(proposal_id, false);
                                "Could not apply change on backend (worker error).".into()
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
        });
        right_col.append(queue.widget());

        root.attach(&left_col, 0, 0, 2, 1);
        root.attach(&right_col, 2, 0, 1, 1);

        let page = Rc::new(Self {
            root,
            messages_box,
            text_view,
            hint_label,
            send_btn: send_btn.clone(),
            pdf_chips_box,
            queue,
            api,
            active_user_id,
            agent,
            profile,
            latest_snapshot: Rc::new(RefCell::new(None)),
            history: Rc::new(RefCell::new(Vec::new())),
            attached_pdfs: Rc::new(RefCell::new(Vec::new())),
            llm_busy: Rc::new(Cell::new(false)),
            sync_in_flight: Rc::new(Cell::new(false)),
            suppress_autohide,
        });

        append_bubble(
            &page.messages_box,
            &ChatMessage {
                sender: Sender::Kumo,
                body: "Hi! I'm Kumo. Tell me what tasks or calendar events you'd like to plan, or attach a PDF with + PDF — I'll queue proposed changes on the right for you to accept or cancel.".into(),
                timestamp: current_hhmm(),
            },
        );

        {
            let ph = placeholder.clone();
            let p = page.clone();
            page.text_view.buffer().connect_changed(move |buf| {
                let text = buf.text(&buf.start_iter(), &buf.end_iter(), false);
                ph.set_visible(text.is_empty());
                p.refresh_send_sensitivity();
            });
        }

        {
            let p = page.clone();
            attach_btn.connect_clicked(move |_| p.open_pdf_picker());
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

    /// Clears the current session's chat messages and LLM conversation history.
    pub fn clear_history(&self) {
        self.history.borrow_mut().clear();
        while let Some(child) = self.messages_box.first_child() {
            self.messages_box.remove(&child);
        }
        append_bubble(
            &self.messages_box,
            &ChatMessage {
                sender: Sender::Kumo,
                body: "Chat cleared! What would you like to plan?".into(),
                timestamp: current_hhmm(),
            },
        );
    }

    /// Runs on popup open: always refreshes lightweight backend tasks/events for
    /// chat context, and runs the full Beeper/Gmail + LLM scan at most **once per
    /// local calendar day** (or whenever `force_scan` is true via Settings → Scan Now).
    pub fn sync_context_on_open(self: &Rc<Self>, user_id: u64, force_scan: bool) {
        if self.sync_in_flight.get() {
            return;
        }
        self.sync_in_flight.set(true);

        let api = self.api.clone();
        let agent = self.agent.clone();
        let profile = self.profile.borrow().clone();
        let today = current_ymd();
        let should_scan = force_scan
            || (profile.auto_sync_on_open && profile.last_auto_sync_date.as_deref() != Some(&today));
        if should_scan {
            self.set_status_hint("Scanning recent Beeper & Gmail messages…");
        }
        let page = self.clone();

        glib::spawn_future_local(async move {
            let fetched = gio::spawn_blocking(move || {
                let feed = ContextFeed::from_env();
                let (snapshot, warnings) = feed.collect_window(
                    &api,
                    user_id,
                    profile.context_past_days,
                    profile.context_future_days,
                    should_scan,
                );
                let llm_outcome = if should_scan && snapshot.has_messages() {
                    Some(agent.run_context_sync(&snapshot, &profile, &api, Some(user_id)))
                } else {
                    None
                };
                (snapshot, warnings, llm_outcome)
            })
            .await;

            page.sync_in_flight.set(false);

            let Ok((snapshot, warnings, llm_outcome)) = fetched else {
                return;
            };

            let msg_count = snapshot.messages.len();
            *page.latest_snapshot.borrow_mut() = Some(snapshot);

            if !warnings.is_empty() {
                page.set_status_hint(&format!("Context note: {}", warnings.join(" · ")));
            }

            if !should_scan {
                return;
            }

            match llm_outcome {
                Some(Ok(res)) => {
                    page.record_daily_sync_completed(&today);
                    let count = res.proposals.len();
                    for p in res.proposals {
                        page.queue.push(p);
                    }
                    if count > 0 {
                        append_bubble(
                            &page.messages_box,
                            &ChatMessage {
                                sender: Sender::Kumo,
                                body: format!(
                                    "Daily scan: checked {msg_count} recent message(s) and queued {count} item(s) for review.\n{}",
                                    res.reply
                                ),
                                timestamp: current_hhmm(),
                            },
                        );
                    }
                    page.set_status_hint(&format!(
                        "Daily scan complete ({msg_count} msg(s), {count} queued)"
                    ));
                }
                Some(Err(err)) => {
                    page.set_status_hint(&format!("Context sync skipped ({err})"));
                }
                None => {
                    // No messages found in window; mark today done so we don't keep polling on reopen.
                    page.record_daily_sync_completed(&today);
                    if warnings.is_empty() {
                        page.set_status_hint("Daily scan complete (no recent messages)");
                    }
                }
            }
        });
    }

    fn record_daily_sync_completed(&self, today: &str) {
        let mut prof = self.profile.borrow_mut();
        prof.last_auto_sync_date = Some(today.to_string());
        let _ = prof.save();
    }

    fn refresh_send_sensitivity(&self) {
        let buf = self.text_view.buffer();
        let has_text = !buf
            .text(&buf.start_iter(), &buf.end_iter(), false)
            .trim()
            .is_empty();
        let has_pdfs = !self.attached_pdfs.borrow().is_empty();
        self.send_btn
            .set_sensitive(!self.llm_busy.get() && (has_text || has_pdfs));
    }

    fn open_pdf_picker(self: &Rc<Self>) {
        let filter = gtk::FileFilter::new();
        filter.set_name(Some("PDF documents (*.pdf)"));
        filter.add_mime_type("application/pdf");
        filter.add_pattern("*.pdf");

        let filters = gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filter);

        let dialog = gtk::FileDialog::builder()
            .title("Import PDF for Kumo")
            .modal(false)
            .filters(&filters)
            .default_filter(&filter)
            .build();

        let window = self
            .root
            .root()
            .and_then(|r| r.downcast::<gtk::Window>().ok());

        // Hide Kumo's Layer::Overlay window while the portal file picker is open
        // and pass `None` as parent: `gtk4-layer-shell` windows are not xdg_toplevels,
        // so passing them to `FileDialog::open` breaks Wayland handle export, and
        // `Layer::Overlay` would otherwise render on top of the picker.
        self.suppress_autohide.set(true);
        if let Some(win) = &window {
            win.set_visible(false);
        }

        let page = self.clone();
        dialog.open(None::<&gtk::Window>, None::<&gio::Cancellable>, move |res| {
            if let Some(win) = &window {
                win.present();
            }
            page.focus_input();

            let suppress = page.suppress_autohide.clone();
            glib::timeout_add_local_once(std::time::Duration::from_millis(300), move || {
                suppress.set(false);
            });

            let file = match res {
                Ok(file) => file,
                Err(err) => {
                    if !err.matches(gtk::DialogError::Dismissed) {
                        page.set_status_hint(&format!("File picker error: {err}"));
                    }
                    return;
                }
            };
            let Some(path) = file.path() else {
                page.set_status_hint("Selected file has no local path.");
                return;
            };

            page.set_status_hint("Parsing PDF…");
            let page_inner = page.clone();
            glib::spawn_future_local(async move {
                let parsed = gio::spawn_blocking(move || ParsedPdf::from_path(&path)).await;
                match parsed {
                    Ok(Ok(pdf)) => {
                        let name = pdf.filename.clone();
                        page_inner.attached_pdfs.borrow_mut().push(pdf);
                        page_inner.rebuild_pdf_chips();
                        page_inner.refresh_send_sensitivity();
                        page_inner.set_status_hint(&format!("Attached \"{name}\" for Kumo"));
                    }
                    Ok(Err(err)) => {
                        page_inner.set_status_hint(&err);
                    }
                    Err(_) => {
                        page_inner.set_status_hint("PDF parser worker failed.");
                    }
                }
            });
        });
    }

    fn rebuild_pdf_chips(self: &Rc<Self>) {
        while let Some(child) = self.pdf_chips_box.first_child() {
            self.pdf_chips_box.remove(&child);
        }

        let pdfs = self.attached_pdfs.borrow().clone();
        self.pdf_chips_box.set_visible(!pdfs.is_empty());

        for (idx, pdf) in pdfs.iter().enumerate() {
            let chip = gtk::Box::new(gtk::Orientation::Horizontal, 4);
            chip.add_css_class("pdf-chip");

            let label = gtk::Label::new(Some(&format!("PDF: {}", pdf.filename)));
            label.add_css_class("pdf-chip-label");
            label.set_ellipsize(pango::EllipsizeMode::End);
            label.set_max_width_chars(24);

            let remove_btn = gtk::Button::with_label("×");
            remove_btn.add_css_class("pdf-chip-remove");
            remove_btn.set_cursor_from_name(Some("pointer"));
            {
                let page = self.clone();
                remove_btn.connect_clicked(move |_| {
                    let mut list = page.attached_pdfs.borrow_mut();
                    if idx < list.len() {
                        list.remove(idx);
                    }
                    drop(list);
                    page.rebuild_pdf_chips();
                    page.refresh_send_sensitivity();
                });
            }

            chip.append(&label);
            chip.append(&remove_btn);
            self.pdf_chips_box.append(&chip);
        }
    }

    fn submit(self: &Rc<Self>) {
        if self.llm_busy.get() {
            return;
        }
        let buf = self.text_view.buffer();
        let text = buf.text(&buf.start_iter(), &buf.end_iter(), false);
        let trimmed = text.trim().to_string();
        let pdfs: Vec<ParsedPdf> = self.attached_pdfs.borrow_mut().drain(..).collect();

        if trimmed.is_empty() && pdfs.is_empty() {
            return;
        }

        self.rebuild_pdf_chips();
        buf.set_text("");

        // Show clean visible bubble (filename tag only, never raw PDF text)
        let visible_body = if pdfs.is_empty() {
            trimmed.clone()
        } else {
            let names: Vec<&str> = pdfs.iter().map(|p| p.filename.as_str()).collect();
            if trimmed.is_empty() {
                format!("[Attached PDF: {}]", names.join(", "))
            } else {
                format!("[Attached PDF: {}]\n{}", names.join(", "), trimmed)
            }
        };

        append_bubble(
            &self.messages_box,
            &ChatMessage {
                sender: Sender::User,
                body: visible_body,
                timestamp: current_hhmm(),
            },
        );

        let prompt_for_llm = if trimmed.is_empty() {
            "Please review the attached PDF file and extract any tasks or calendar events mentioned.".to_string()
        } else {
            trimmed
        };
        let hidden_pdf_contexts: Vec<String> = pdfs.iter().map(ParsedPdf::to_llm_context).collect();

        self.llm_busy.set(true);
        self.refresh_send_sensitivity();
        self.set_status_hint("Kumo is thinking…");

        // Create the live Kumo reply bubble right away so tokens stream directly into it.
        let reply_label = append_bubble(
            &self.messages_box,
            &ChatMessage {
                sender: Sender::Kumo,
                body: "…".into(),
                timestamp: current_hhmm(),
            },
        );

        let history = self.history.borrow().clone();
        let snapshot = self.latest_snapshot.borrow().clone();
        let profile = self.profile.borrow().clone();
        let api = self.api.clone();
        let user_id = self.active_user_id.get();
        let agent = self.agent.clone();
        let page = self.clone();

        let (tx, rx) = mpsc::channel::<StreamEvent>();
        thread::spawn(move || {
            let fresh_snapshot = match (snapshot, user_id) {
                (Some(snap), _) => Some(snap),
                (None, Some(uid)) => {
                    let (snap, _) = ContextFeed::from_env().collect_window(
                        &api,
                        uid,
                        profile.context_past_days,
                        profile.context_future_days,
                        false,
                    );
                    Some(snap)
                }
                (None, None) => None,
            };
            let tx_events = tx.clone();
            let res = agent.run_turn_streaming(
                &history,
                &prompt_for_llm,
                &hidden_pdf_contexts,
                fresh_snapshot.as_ref(),
                &profile,
                &api,
                user_id,
                move |ev| {
                    let _ = tx_events.send(ev);
                },
            );
            let _ = tx.send(StreamEvent::Done(res));
        });

        let rx = Arc::new(Mutex::new(rx));
        glib::spawn_future_local(async move {
            let mut streamed = String::new();
            let mut saw_tool = false;

            loop {
                let rx_clone = rx.clone();
                let next = gio::spawn_blocking(move || rx_clone.lock().ok()?.recv().ok()).await;
                let Ok(Some(ev)) = next else {
                    page.llm_busy.set(false);
                    page.refresh_send_sensitivity();
                    if streamed.trim().is_empty() {
                        reply_label.set_label("Worker error while waiting for Kumo.");
                    }
                    page.set_status_hint("LLM worker error");
                    break;
                };

                match ev {
                    StreamEvent::Delta(chunk) => {
                        if saw_tool && !streamed.is_empty() && !streamed.ends_with('\n') {
                            streamed.push_str("\n\n");
                        }
                        saw_tool = false;
                        streamed.push_str(&chunk);
                        reply_label.set_label(streamed.trim_start());
                        page.set_status_hint("Kumo is replying…");
                    }
                    StreamEvent::ToolStatus(status) => {
                        saw_tool = true;
                        page.set_status_hint(&status);
                    }
                    StreamEvent::Proposal(proposal) => {
                        page.queue.push(proposal);
                    }
                    StreamEvent::Done(Ok(outcome)) => {
                        page.llm_busy.set(false);
                        page.refresh_send_sensitivity();
                        page.history
                            .borrow_mut()
                            .extend(outcome.appended_history);
                        if streamed.trim().is_empty() {
                            reply_label.set_label(&outcome.reply);
                        } else {
                            reply_label.set_label(streamed.trim());
                        }
                        page.set_status_hint(&format!(
                            "Ready · {}",
                            page.agent.endpoint_summary()
                        ));
                        break;
                    }
                    StreamEvent::Done(Err(err)) => {
                        page.llm_busy.set(false);
                        page.refresh_send_sensitivity();
                        reply_label.set_label(&format!("I couldn't reach the LLM server: {err}"));
                        page.set_status_hint("LLM unreachable — check gemma4-26b-basalt");
                        break;
                    }
                }
            }
        });
    }
}

fn append_bubble(container: &gtk::Box, msg: &ChatMessage) -> gtk::Label {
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
    bubble
}

fn current_hhmm() -> String {
    glib::DateTime::now_local()
        .and_then(|d| d.format("%H:%M"))
        .map(|s| s.to_string())
        .unwrap_or_default()
}

fn current_ymd() -> String {
    glib::DateTime::now_local()
        .and_then(|d| d.format("%Y-%m-%d"))
        .map(|s| s.to_string())
        .unwrap_or_default()
}
