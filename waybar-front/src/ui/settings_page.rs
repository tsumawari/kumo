//! Full Settings page (opened from the top-right gear button in `TopBar`).
//!
//! Left column:
//! - Custom system prompt context & instructions (`TextView`)
//! - User personality & priorities description (`TextView`)
//! - Context window (past/future days, auto-sync toggle) & LLM parameters (temperature, max tokens)
//! - Integrations status + Clear Chat + Save Assistant Settings
//!
//! Right column:
//! - All 10 backend gate & priority list weights persisted per user via
//!   `GET/PUT/DELETE /api/users/{id}/weights` (triggers live WebSocket recalculation).

use gtk::gio;
use gtk::glib;
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::api::{ApiClient, SettingsPatch, UserSettings, UserWeights};
use crate::llm::KumoAgent;
use crate::local_config::LocalConfig;
use crate::profile::UserProfile;
use crate::ui::connections_card::build_connections_card;

pub struct SettingsPage {
    root: gtk::ScrolledWindow,
    api: ApiClient,
    active_user_id: Rc<Cell<Option<u64>>>,
    profile: Rc<RefCell<UserProfile>>,
    left_status: gtk::Label,
    sys_tv: gtk::TextView,
    bio_tv: gtk::TextView,
    past_spin: gtk::SpinButton,
    future_spin: gtk::SpinButton,
    auto_sync_switch: gtk::Switch,
    temp_spin: gtk::SpinButton,
    max_tok_spin: gtk::SpinButton,
    weights_status: gtk::Label,
    // All 10 backend weight spin buttons
    w_importance: gtk::SpinButton,
    w_time_of_work: gtk::SpinButton,
    w_deadline: gtk::SpinButton,
    w_thresh_work: gtk::SpinButton,
    w_imp_exp: gtk::SpinButton,
    w_pressure: gtk::SpinButton,
    w_deadline_buf: gtk::SpinButton,
    w_enjoyment: gtk::SpinButton,
    w_slack_deadline: gtk::SpinButton,
    w_deadline_cap: gtk::SpinButton,
}

impl SettingsPage {
    pub fn new<F, M, C>(
        api: ApiClient,
        agent: KumoAgent,
        active_user_id: Rc<Cell<Option<u64>>>,
        profile: Rc<RefCell<UserProfile>>,
        local_config: Rc<RefCell<LocalConfig>>,
        on_clear_chat: F,
        on_scan_now: M,
        on_connections_saved: C,
    ) -> Rc<Self>
    where
        F: Fn() + 'static,
        M: Fn() + 'static,
        C: Fn() + 'static,
    {
        let grid = gtk::Grid::new();
        grid.add_css_class("settings-page");
        grid.set_column_homogeneous(true);
        grid.set_column_spacing(16);
        grid.set_row_spacing(12);
        grid.set_hexpand(true);
        grid.set_vexpand(true);

        let cur = profile.borrow().clone();

        // ── Left column: Assistant, System Prompt & Context ──────────────────
        let left_col = gtk::Box::new(gtk::Orientation::Vertical, 12);
        left_col.set_hexpand(true);

        // Card 1: System prompt context + Personality description
        let prompt_card = settings_card("System Prompt & Persona");

        let sys_label = field_caption(
            "Extra system prompt context (appended directly to Kumo's system prompt):",
        );
        let sys_view = make_multiline_editor(&cur.system_prompt_extra, 92);

        let bio_label = field_caption(
            "Personality & priorities (helps Kumo infer priority 1–10 and enjoyment 1–10):",
        );
        let bio_view = make_multiline_editor(&cur.description, 74);

        prompt_card.append(&sys_label);
        prompt_card.append(&sys_view.0);
        prompt_card.append(&bio_label);
        prompt_card.append(&bio_view.0);

        // Card 2: Context window & LLM generation parameters
        let llm_card = settings_card("Context Window & LLM");

        let past_spin = make_spin(cur.context_past_days as f64, 1.0, 30.0, 1.0, 0);
        let future_spin = make_spin(cur.context_future_days as f64, 1.0, 90.0, 1.0, 0);
        let auto_sync_switch = gtk::Switch::builder()
            .active(cur.auto_sync_on_open)
            .halign(gtk::Align::End)
            .valign(gtk::Align::Center)
            .build();
        let temp_spin = make_spin(cur.temperature as f64, 0.0, 2.0, 0.05, 2);
        let max_tok_spin = make_spin(cur.max_tokens as f64, 128.0, 8192.0, 128.0, 0);

        llm_card.append(&setting_row("Past context lookback (days)", &past_spin));
        llm_card.append(&setting_row("Future schedule lookahead (days)", &future_spin));
        llm_card.append(&setting_row("Auto-sync once/day on first open", &auto_sync_switch));
        llm_card.append(&setting_row("LLM temperature", &temp_spin));
        llm_card.append(&setting_row("Max reply tokens", &max_tok_spin));

        let connections_card = build_connections_card(
            api.clone(),
            agent,
            local_config,
            on_connections_saved,
        );

        // Left action bar
        let left_status = gtk::Label::builder()
            .label("")
            .xalign(0.0)
            .hexpand(true)
            .build();
        left_status.add_css_class("settings-feedback");

        let scan_now_btn = gtk::Button::with_label("Scan Now");
        scan_now_btn.add_css_class("settings-secondary-btn");
        scan_now_btn.set_cursor_from_name(Some("pointer"));
        {
            let status = left_status.clone();
            scan_now_btn.connect_clicked(move |_| {
                on_scan_now();
                status.set_label("Scanning recent Beeper & Gmail messages…");
            });
        }

        let clear_chat_btn = gtk::Button::with_label("Clear Chat");
        clear_chat_btn.add_css_class("settings-secondary-btn");
        clear_chat_btn.set_cursor_from_name(Some("pointer"));
        {
            let status = left_status.clone();
            clear_chat_btn.connect_clicked(move |_| {
                on_clear_chat();
                status.set_label("Chat history cleared");
            });
        }

        let save_assistant_btn = gtk::Button::with_label("Save");
        save_assistant_btn.add_css_class("chat-send-btn");
        save_assistant_btn.set_cursor_from_name(Some("pointer"));

        let left_actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        left_actions.append(&left_status);
        left_actions.append(&scan_now_btn);
        left_actions.append(&clear_chat_btn);
        left_actions.append(&save_assistant_btn);

        left_col.append(&prompt_card);
        left_col.append(&llm_card);
        left_col.append(&left_actions);
        left_col.append(&connections_card);

        // ── Right column: All 10 Gate & Priority Weights ─────────────────────
        let right_col = gtk::Box::new(gtk::Orientation::Vertical, 12);
        right_col.set_hexpand(true);

        let def = UserWeights::default();

        // Gate router weights
        let gate_card = settings_card("Gate Router Weights");
        gate_card.append(&formula_caption(
            "gate = w_imp * P + w_work * T - w_due * dt   (work if gate > thresh_work)",
        ));
        let w_importance = make_spin(def.importance_weight, -20.0, 50.0, 0.1, 2);
        let w_time_of_work = make_spin(def.time_of_work_weight, -20.0, 50.0, 0.1, 2);
        let w_deadline = make_spin(def.deadline_weight, -20.0, 50.0, 0.05, 2);
        let w_thresh_work = make_spin(def.thresh_work, -200.0, 200.0, 0.5, 2);
        gate_card.append(&setting_row("Importance weight (shared w/ slack)", &w_importance));
        gate_card.append(&setting_row("Time of work weight", &w_time_of_work));
        gate_card.append(&setting_row("Deadline weight (per hour)", &w_deadline));
        gate_card.append(&setting_row("Work threshold (thresh_work)", &w_thresh_work));

        // Work list priority weights
        let work_card = settings_card("Work List Priority");
        work_card.append(&formula_caption(
            "(P ^ imp_exp) * ((T / (max(dt, 0) + buffer)) ^ pressure)",
        ));
        let w_imp_exp = make_spin(def.importance_exponent, 0.0, 10.0, 0.1, 2);
        let w_pressure = make_spin(def.pressure_component, 0.0, 10.0, 0.1, 2);
        let w_deadline_buf = make_spin(def.deadline_buffer, 0.05, 72.0, 0.25, 2);
        work_card.append(&setting_row("Importance exponent", &w_imp_exp));
        work_card.append(&setting_row("Pressure component", &w_pressure));
        work_card.append(&setting_row("Deadline buffer (hours, > 0)", &w_deadline_buf));

        // Slack list priority weights
        let slack_card = settings_card("Slack List Priority");
        slack_card.append(&formula_caption(
            "w_enj * E + w_imp * P + w_sdue * clamp(1 - dt / cap, 0, 1)",
        ));
        let w_enjoyment = make_spin(def.enjoyment_weight, -20.0, 50.0, 0.1, 2);
        let w_slack_deadline = make_spin(def.slack_deadline_weight, -20.0, 50.0, 0.25, 2);
        let w_deadline_cap = make_spin(def.deadline_cap, 1.0, 2160.0, 12.0, 1);
        slack_card.append(&setting_row("Enjoyment weight", &w_enjoyment));
        slack_card.append(&setting_row("Slack deadline weight", &w_slack_deadline));
        slack_card.append(&setting_row("Deadline cap (hours, > 0)", &w_deadline_cap));

        let weights_status = gtk::Label::builder()
            .label("")
            .xalign(0.0)
            .hexpand(true)
            .build();
        weights_status.add_css_class("settings-feedback");

        let reset_weights_btn = gtk::Button::with_label("Reset Defaults");
        reset_weights_btn.add_css_class("settings-secondary-btn");
        reset_weights_btn.set_cursor_from_name(Some("pointer"));

        let save_weights_btn = gtk::Button::with_label("Save & Recalculate");
        save_weights_btn.add_css_class("chat-send-btn");
        save_weights_btn.set_cursor_from_name(Some("pointer"));

        let right_actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        right_actions.append(&weights_status);
        right_actions.append(&reset_weights_btn);
        right_actions.append(&save_weights_btn);

        right_col.append(&gate_card);
        right_col.append(&work_card);
        right_col.append(&slack_card);
        right_col.append(&right_actions);

        grid.attach(&left_col, 0, 0, 1, 1);
        grid.attach(&right_col, 1, 0, 1, 1);

        let root = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vscrollbar_policy(gtk::PolicyType::Automatic)
            .vexpand(true)
            .hexpand(true)
            .child(&grid)
            .build();
        root.add_css_class("kumo-scroll");

        let page = Rc::new(Self {
            root,
            api,
            active_user_id,
            profile,
            left_status,
            sys_tv: sys_view.1,
            bio_tv: bio_view.1,
            past_spin,
            future_spin,
            auto_sync_switch,
            temp_spin,
            max_tok_spin,
            weights_status,
            w_importance,
            w_time_of_work,
            w_deadline,
            w_thresh_work,
            w_imp_exp,
            w_pressure,
            w_deadline_buf,
            w_enjoyment,
            w_slack_deadline,
            w_deadline_cap,
        });

        {
            let p = page.clone();
            save_assistant_btn.connect_clicked(move |_| p.save_profile_to_backend());
        }
        {
            let p = page.clone();
            save_weights_btn.connect_clicked(move |_| p.save_weights_to_backend());
        }
        {
            let p = page.clone();
            reset_weights_btn.connect_clicked(move |_| p.reset_weights_on_backend());
        }

        page
    }

    pub fn widget(&self) -> &gtk::ScrolledWindow {
        &self.root
    }

    /// Applies synced backend `UserSettings` to both the in-memory profile, local cache,
    /// and every prompt/context/LLM/weight widget in Settings.
    pub fn apply_settings(&self, s: &UserSettings) {
        let prof = s.to_profile();
        self.sys_tv.buffer().set_text(&prof.system_prompt_extra);
        self.bio_tv.buffer().set_text(&prof.description);
        self.past_spin.set_value(prof.context_past_days as f64);
        self.future_spin.set_value(prof.context_future_days as f64);
        self.auto_sync_switch.set_active(prof.auto_sync_on_open);
        self.temp_spin.set_value(prof.temperature as f64);
        self.max_tok_spin.set_value(prof.max_tokens as f64);
        let _ = prof.save();
        *self.profile.borrow_mut() = prof;
        self.apply_weights_to_spins(&s.to_weights());
    }

    /// Loads the user's persisted prompts, LLM settings, and weights from the Go backend.
    pub fn load_settings_from_backend(self: &Rc<Self>) {
        let api = self.api.clone();
        let cached_uid = self.active_user_id.get();
        let page = self.clone();

        glib::spawn_future_local(async move {
            let res = gio::spawn_blocking(move || {
                let uid = match cached_uid {
                    Some(id) => id,
                    None => api.ensure_default_user()?.id,
                };
                let settings = api.get_user_settings(uid)?;
                Ok::<(u64, UserSettings), crate::api::ApiError>((uid, settings))
            })
            .await;

            match res {
                Ok(Ok((uid, s))) => {
                    page.active_user_id.set(Some(uid));
                    page.apply_settings(&s);
                }
                Ok(Err(err)) => {
                    page.weights_status
                        .set_label(&format!("Backend offline ({err})"));
                }
                Err(_) => {}
            }
        });
    }

    fn save_profile_to_backend(self: &Rc<Self>) {
        let prev_sync_date = self.profile.borrow().last_auto_sync_date.clone();
        let updated = UserProfile {
            description: read_text_view(&self.bio_tv),
            system_prompt_extra: read_text_view(&self.sys_tv),
            context_past_days: self.past_spin.value() as i32,
            context_future_days: self.future_spin.value() as i32,
            auto_sync_on_open: self.auto_sync_switch.is_active(),
            last_auto_sync_date: prev_sync_date,
            temperature: self.temp_spin.value() as f32,
            max_tokens: self.max_tok_spin.value() as u32,
        };
        let local_err = updated.save().err();
        *self.profile.borrow_mut() = updated.clone();
        self.left_status.set_label("Saving & syncing to backend…");

        let api = self.api.clone();
        let cached_uid = self.active_user_id.get();
        let patch = SettingsPatch::from(&updated);
        let page = self.clone();

        glib::spawn_future_local(async move {
            let res = gio::spawn_blocking(move || {
                let uid = match cached_uid {
                    Some(id) => id,
                    None => api.ensure_default_user()?.id,
                };
                let saved = api.patch_user_settings(uid, &patch)?;
                Ok::<(u64, UserSettings), crate::api::ApiError>((uid, saved))
            })
            .await;

            match res {
                Ok(Ok((uid, saved))) => {
                    page.active_user_id.set(Some(uid));
                    page.apply_settings(&saved);
                    page.left_status
                        .set_label("Saved & synced across devices");
                }
                Ok(Err(err)) => {
                    if let Some(le) = local_err {
                        page.left_status
                            .set_label(&format!("Save failed: {le}; backend: {err}"));
                    } else {
                        page.left_status
                            .set_label(&format!("Saved locally (backend offline: {err})"));
                    }
                }
                Err(_) => {
                    page.left_status.set_label("Saved locally");
                }
            }
        });
    }

    fn read_weights_from_spins(&self) -> UserWeights {
        UserWeights {
            user_id: self.active_user_id.get().unwrap_or(0),
            importance_weight: self.w_importance.value(),
            time_of_work_weight: self.w_time_of_work.value(),
            deadline_weight: self.w_deadline.value(),
            thresh_work: self.w_thresh_work.value(),
            importance_exponent: self.w_imp_exp.value(),
            pressure_component: self.w_pressure.value(),
            deadline_buffer: self.w_deadline_buf.value(),
            enjoyment_weight: self.w_enjoyment.value(),
            slack_deadline_weight: self.w_slack_deadline.value(),
            deadline_cap: self.w_deadline_cap.value(),
        }
    }

    fn apply_weights_to_spins(&self, w: &UserWeights) {
        self.w_importance.set_value(w.importance_weight);
        self.w_time_of_work.set_value(w.time_of_work_weight);
        self.w_deadline.set_value(w.deadline_weight);
        self.w_thresh_work.set_value(w.thresh_work);
        self.w_imp_exp.set_value(w.importance_exponent);
        self.w_pressure.set_value(w.pressure_component);
        self.w_deadline_buf.set_value(w.deadline_buffer);
        self.w_enjoyment.set_value(w.enjoyment_weight);
        self.w_slack_deadline.set_value(w.slack_deadline_weight);
        self.w_deadline_cap.set_value(w.deadline_cap);
    }

    fn save_weights_to_backend(self: &Rc<Self>) {
        let weights = self.read_weights_from_spins();
        let api = self.api.clone();
        let cached_uid = self.active_user_id.get();
        let page = self.clone();
        self.weights_status.set_label("Saving & recalculating…");

        glib::spawn_future_local(async move {
            let res = gio::spawn_blocking(move || {
                let uid = match cached_uid {
                    Some(id) => id,
                    None => api.ensure_default_user()?.id,
                };
                let saved = api.update_user_weights(uid, &weights)?;
                Ok::<(u64, UserWeights), crate::api::ApiError>((uid, saved))
            })
            .await;

            match res {
                Ok(Ok((uid, saved))) => {
                    page.active_user_id.set(Some(uid));
                    page.apply_weights_to_spins(&saved);
                    page.weights_status
                        .set_label("Saved · task lists recalculated & pushed to bar");
                }
                Ok(Err(err)) => {
                    page.weights_status.set_label(&format!("Save failed: {err}"));
                }
                Err(_) => {
                    page.weights_status.set_label("Worker error saving weights");
                }
            }
        });
    }

    fn reset_weights_on_backend(self: &Rc<Self>) {
        let api = self.api.clone();
        let cached_uid = self.active_user_id.get();
        let page = self.clone();
        self.weights_status.set_label("Resetting defaults…");

        glib::spawn_future_local(async move {
            let res = gio::spawn_blocking(move || {
                let uid = match cached_uid {
                    Some(id) => id,
                    None => api.ensure_default_user()?.id,
                };
                let defaults = api.reset_user_weights(uid)?;
                Ok::<(u64, UserWeights), crate::api::ApiError>((uid, defaults))
            })
            .await;

            match res {
                Ok(Ok((uid, defaults))) => {
                    page.active_user_id.set(Some(uid));
                    page.apply_weights_to_spins(&defaults);
                    page.weights_status
                        .set_label("Reset to defaults · task lists recalculated");
                }
                Ok(Err(err)) => {
                    page.weights_status
                        .set_label(&format!("Reset failed: {err}"));
                }
                Err(_) => {
                    page.weights_status
                        .set_label("Worker error resetting weights");
                }
            }
        });
    }
}

fn settings_card(title: &str) -> gtk::Box {
    let card = gtk::Box::new(gtk::Orientation::Vertical, 7);
    card.add_css_class("settings-card");
    let heading = gtk::Label::builder().label(title).xalign(0.0).build();
    heading.add_css_class("settings-card-title");
    card.append(&heading);
    card
}

fn field_caption(text: &str) -> gtk::Label {
    let lbl = gtk::Label::builder()
        .label(text)
        .xalign(0.0)
        .wrap(true)
        .build();
    lbl.add_css_class("settings-caption");
    lbl
}

fn formula_caption(text: &str) -> gtk::Label {
    let lbl = gtk::Label::builder()
        .label(text)
        .xalign(0.0)
        .wrap(true)
        .build();
    lbl.add_css_class("settings-formula");
    lbl
}

fn make_multiline_editor(initial: &str, min_height: i32) -> (gtk::ScrolledWindow, gtk::TextView) {
    let tv = gtk::TextView::builder()
        .wrap_mode(gtk::WrapMode::WordChar)
        .accepts_tab(false)
        .build();
    tv.add_css_class("settings-textarea");
    tv.buffer().set_text(initial);

    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .min_content_height(min_height)
        .max_content_height(min_height + 40)
        .child(&tv)
        .build();
    scroll.add_css_class("settings-textarea-scroll");
    (scroll, tv)
}

fn make_spin(val: f64, min: f64, max: f64, step: f64, digits: u32) -> gtk::SpinButton {
    let adj = gtk::Adjustment::new(val, min, max, step, step * 5.0, 0.0);
    let spin = gtk::SpinButton::new(Some(&adj), step, digits);
    spin.add_css_class("settings-spin");
    spin.set_numeric(true);
    spin.set_width_chars(7);
    spin
}

fn setting_row(label: &str, control: &impl IsA<gtk::Widget>) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    row.set_valign(gtk::Align::Center);
    let lbl = gtk::Label::builder()
        .label(label)
        .xalign(0.0)
        .hexpand(true)
        .build();
    lbl.add_css_class("settings-row-label");
    row.append(&lbl);
    row.append(control);
    row
}

fn read_text_view(tv: &gtk::TextView) -> String {
    let buf = tv.buffer();
    buf.text(&buf.start_iter(), &buf.end_iter(), false)
        .trim()
        .to_string()
}
