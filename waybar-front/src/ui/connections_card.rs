//! Device-local API, LLM endpoint preset, and Token configuration card for desktop Settings.
//! Mirrors Android's Backend / LLM / Token settings while remaining device-local (`~/.config/kumo/local_config.json`).

use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::api::ApiClient;
use crate::context::ContextFeed;
use crate::llm::KumoAgent;
use crate::local_config::{LlmPreset, LocalConfig};
use crate::ui::segmented_toggle::SegmentedToggle;

pub fn build_connections_card<F>(
    api: ApiClient,
    agent: KumoAgent,
    local_config: Rc<RefCell<LocalConfig>>,
    on_connections_saved: F,
) -> gtk::Box
where
    F: Fn() + 'static,
{
    let cur = local_config.borrow().clone();

    let card = gtk::Box::new(gtk::Orientation::Vertical, 7);
    card.add_css_class("settings-card");

    let heading = gtk::Label::builder()
        .label("APIs, Models & Tokens")
        .xalign(0.0)
        .build();
    heading.add_css_class("settings-card-title");
    card.append(&heading);

    let caption = gtk::Label::builder()
        .label("Device-local endpoints & tokens (~/.config/kumo/local_config.json)")
        .xalign(0.0)
        .wrap(true)
        .build();
    caption.add_css_class("settings-caption");
    card.append(&caption);

    let backend_entry = make_entry(&cur.backend_url, "http://127.0.0.1:47821");
    let llm_url_entry = make_entry(&cur.llm_base_url, "http://127.0.0.1:28477/v1");
    let llm_model_entry = make_entry(&cur.llm_model, "gemma4-26b");
    let llm_key_entry = make_password(&cur.llm_api_key, "Blank uses preset key file");
    let gmail_token_entry = make_password(&cur.gmail_access_token, "Optional OAuth2 access token");
    let beeper_url_entry = make_entry(&cur.beeper_url, "http://127.0.0.1:23373");
    let beeper_token_entry = make_password(&cur.beeper_token, "Optional Bearer token");

    let selected_preset = Rc::new(Cell::new(cur.llm_preset));
    let preset_toggle = {
        let preset_cell = selected_preset.clone();
        let url_e = llm_url_entry.clone();
        let model_e = llm_model_entry.clone();
        SegmentedToggle::new(
            &[
                (LlmPreset::BasaltGemma26b, "Gemma 26B"),
                (LlmPreset::BasaltQwen4, "Qwen4 35B"),
                (LlmPreset::CustomOpenAi, "Custom API"),
            ],
            cur.llm_preset,
            "compact-toggle",
            move |preset| {
                preset_cell.set(preset);
                url_e.set_text(preset.default_base_url());
                model_e.set_text(preset.default_model());
            },
        )
    };
    card.append(preset_toggle.widget());

    card.append(&labeled_row("Backend URL", &backend_entry));
    card.append(&labeled_row("LLM Base URL", &llm_url_entry));
    card.append(&labeled_row("LLM Model", &llm_model_entry));
    card.append(&labeled_row("LLM API Key", &llm_key_entry));
    card.append(&labeled_row("Gmail Token", &gmail_token_entry));
    card.append(&labeled_row("Beeper URL", &beeper_url_entry));
    card.append(&labeled_row("Beeper Token", &beeper_token_entry));

    let summary_lbl = gtk::Label::builder()
        .label(&format_summary(&api, &agent))
        .xalign(0.0)
        .wrap(true)
        .build();
    summary_lbl.add_css_class("settings-integrations-card");
    card.append(&summary_lbl);

    let feedback_lbl = gtk::Label::builder()
        .label("")
        .xalign(0.0)
        .hexpand(true)
        .build();
    feedback_lbl.add_css_class("settings-feedback");

    let save_btn = gtk::Button::with_label("Save & Apply");
    save_btn.add_css_class("chat-send-btn");
    save_btn.set_cursor_from_name(Some("pointer"));
    {
        let api = api.clone();
        let agent = agent.clone();
        let local_config = local_config.clone();
        let summary_lbl = summary_lbl.clone();
        let feedback_lbl = feedback_lbl.clone();
        let preset_cell = selected_preset.clone();
        let backend_e = backend_entry.clone();
        let llm_url_e = llm_url_entry.clone();
        let llm_model_e = llm_model_entry.clone();
        let llm_key_e = llm_key_entry.clone();
        let gmail_e = gmail_token_entry.clone();
        let beeper_url_e = beeper_url_entry.clone();
        let beeper_tok_e = beeper_token_entry.clone();

        save_btn.connect_clicked(move |_| {
            let preset = preset_cell.get();
            let updated = LocalConfig {
                backend_url: non_empty_or(backend_e.text().as_str(), "http://127.0.0.1:47821"),
                llm_preset: preset,
                llm_base_url: non_empty_or(llm_url_e.text().as_str(), preset.default_base_url()),
                llm_model: non_empty_or(llm_model_e.text().as_str(), preset.default_model()),
                llm_api_key: llm_key_e.text().trim().to_string(),
                gmail_access_token: gmail_e.text().trim().to_string(),
                beeper_url: non_empty_or(beeper_url_e.text().as_str(), "http://127.0.0.1:23373"),
                beeper_token: beeper_tok_e.text().trim().to_string(),
            };
            match updated.save() {
                Ok(()) => {
                    api.set_base_url(&updated.backend_url);
                    agent.update_from_local_config(&updated);
                    *local_config.borrow_mut() = updated;
                    summary_lbl.set_label(&format_summary(&api, &agent));
                    feedback_lbl.set_label("Saved & applied live");
                    on_connections_saved();
                }
                Err(err) => feedback_lbl.set_label(&format!("Save failed: {err}")),
            }
        });
    }

    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    footer.append(&feedback_lbl);
    footer.append(&save_btn);
    card.append(&footer);

    card
}

fn format_summary(api: &ApiClient, agent: &KumoAgent) -> String {
    format!(
        "Backend: {} · LLM: {}\nSources: {}",
        api.base_url(),
        agent.endpoint_summary(),
        ContextFeed::from_env().status_summary()
    )
}

fn make_entry(initial: &str, placeholder: &str) -> gtk::Entry {
    let e = gtk::Entry::builder()
        .text(initial)
        .placeholder_text(placeholder)
        .hexpand(true)
        .build();
    e.add_css_class("settings-entry");
    e
}

fn make_password(initial: &str, placeholder: &str) -> gtk::PasswordEntry {
    let e = gtk::PasswordEntry::builder()
        .text(initial)
        .placeholder_text(placeholder)
        .show_peek_icon(true)
        .hexpand(true)
        .build();
    e.add_css_class("settings-entry");
    e
}

fn labeled_row(label: &str, widget: &impl IsA<gtk::Widget>) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.set_valign(gtk::Align::Center);
    let lbl = gtk::Label::builder()
        .label(label)
        .xalign(0.0)
        .width_chars(12)
        .build();
    lbl.add_css_class("settings-row-label");
    row.append(&lbl);
    row.append(widget);
    row
}

fn non_empty_or(val: &str, fallback: &str) -> String {
    let t = val.trim();
    if t.is_empty() {
        fallback.to_string()
    } else {
        t.to_string()
    }
}
