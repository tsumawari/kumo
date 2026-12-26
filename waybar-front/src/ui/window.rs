//! Main Kumo popup window:
//! - Layer-shell overlay anchored under the Waybar date pill
//! - Single shared `TopBar` (`Chat | Schedule` + Kumo Profile Settings popover)
//! - `gtk::Stack` switching cleanly between `ChatPage` and `SchedulePage`
//! - Single DRY `refresh_from_backend` sync updating Chat status, Schedule view
//!   (calendar events + task deadline lines), and on-open LLM context sync

use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use crate::api::{ApiClient, events::parse_events_ws_payload};
use crate::bar_socket;
use crate::llm::KumoAgent;
use crate::local_config::LocalConfig;
use crate::model::Page;
use crate::profile::UserProfile;
use crate::ui::chat_page::ChatPage;
use crate::ui::schedule_page::SchedulePage;
use crate::ui::settings_page::SettingsPage;
use crate::ui::top_bar::TopBar;

const WINDOW_WIDTH: i32 = 980;
const WINDOW_HEIGHT: i32 = 640;

pub struct AppWindow {
    window: gtk::ApplicationWindow,
    css: gtk::CssProvider,
    api: ApiClient,
    active_user_id: Rc<Cell<Option<u64>>>,
    chat_page: Rc<ChatPage>,
    schedule_page: Rc<SchedulePage>,
    settings_page: Rc<SettingsPage>,
    _top_bar: TopBar,
    hidden_at: Cell<Option<Instant>>,
}

impl AppWindow {
    pub fn new(app: &gtk::Application) -> Rc<Self> {
        let window = gtk::ApplicationWindow::builder()
            .application(app)
            .title("Kumo")
            .resizable(true)
            .build();
        window.add_css_class("kumo");

        // Full-screen transparent backdrop on Layer::Overlay with Exclusive keyboard
        // focus so Hyprland's `follow_mouse` never steals focus on hover; only clicking
        // outside the card, pressing Escape, or toggling from Waybar dismisses Kumo.
        window.init_layer_shell();
        window.set_namespace(Some("kumo"));
        window.set_layer(Layer::Overlay);
        window.set_anchor(Edge::Top, true);
        window.set_anchor(Edge::Bottom, true);
        window.set_anchor(Edge::Left, true);
        window.set_anchor(Edge::Right, true);
        window.set_exclusive_zone(0);
        window.set_keyboard_mode(KeyboardMode::Exclusive);

        let backdrop = gtk::Box::new(gtk::Orientation::Vertical, 0);
        backdrop.add_css_class("kumo-backdrop");
        backdrop.set_hexpand(true);
        backdrop.set_vexpand(true);

        let card = gtk::Box::new(gtk::Orientation::Vertical, 14);
        card.add_css_class("kumo-card");
        card.set_size_request(WINDOW_WIDTH, WINDOW_HEIGHT);
        card.set_halign(gtk::Align::Start);
        card.set_valign(gtk::Align::Start);
        card.set_hexpand(false);
        card.set_vexpand(false);
        card.set_margin_top(8);
        card.set_margin_start(14);

        let stack = gtk::Stack::new();
        stack.set_transition_type(gtk::StackTransitionType::Crossfade);
        stack.set_transition_duration(160);
        stack.set_vexpand(true);
        stack.set_hexpand(true);

        let local_config = Rc::new(RefCell::new(LocalConfig::load()));
        let api = ApiClient::new(local_config.borrow().backend_url.clone());
        let agent = KumoAgent::from_local_config(&local_config.borrow());
        let profile = Rc::new(RefCell::new(UserProfile::load()));
        let active_user_id = Rc::new(Cell::new(None));
        let schedule_page = SchedulePage::new();

        // Late-bound Weak<AppWindow> slot so ChatPage and TopBar reuse the
        // exact same `refresh_from_backend` sync path (DRY).
        let self_weak: Rc<RefCell<Weak<Self>>> = Rc::new(RefCell::new(Weak::new()));
        let trigger_refresh = {
            let self_weak = self_weak.clone();
            Rc::new(move || {
                if let Some(win) = self_weak.borrow().upgrade() {
                    win.refresh_from_backend(false);
                }
            })
        };

        let chat_page = ChatPage::new(
            api.clone(),
            active_user_id.clone(),
            agent.clone(),
            profile.clone(),
            {
                let trigger = trigger_refresh.clone();
                move || trigger()
            },
        );

        let settings_page = SettingsPage::new(
            api.clone(),
            agent.clone(),
            active_user_id.clone(),
            profile.clone(),
            local_config,
            {
                let chat = chat_page.clone();
                move || chat.clear_history()
            },
            {
                let chat = chat_page.clone();
                let uid_cell = active_user_id.clone();
                move || {
                    if let Some(uid) = uid_cell.get() {
                        chat.sync_context_on_open(uid, true);
                    }
                }
            },
            {
                let trigger = trigger_refresh.clone();
                move || trigger()
            },
        );

        stack.add_named(chat_page.widget(), Some(Page::Chat.stack_name()));
        stack.add_named(schedule_page.widget(), Some(Page::Schedule.stack_name()));
        stack.add_named(settings_page.widget(), Some("settings"));
        stack.set_visible_child_name(Page::Chat.stack_name());

        let active_page = Rc::new(Cell::new(Page::Chat));

        // One shared TopBar instance used for Chat, Schedule, and Settings
        let top_bar = {
            let stack_for_page = stack.clone();
            let trigger = trigger_refresh.clone();
            let active_page_for_tab = active_page.clone();

            let stack_for_settings = stack.clone();
            let active_page_for_settings = active_page.clone();
            let settings_ref = settings_page.clone();

            TopBar::new(
                Page::Chat,
                move |page| {
                    active_page_for_tab.set(page);
                    stack_for_page.set_visible_child_name(page.stack_name());
                    if page == Page::Schedule {
                        trigger();
                    }
                },
                move |open| {
                    if open {
                        settings_ref.load_settings_from_backend();
                        stack_for_settings.set_visible_child_name("settings");
                    } else {
                        stack_for_settings
                            .set_visible_child_name(active_page_for_settings.get().stack_name());
                    }
                },
            )
        };

        card.append(top_bar.widget());
        card.append(&stack);
        backdrop.append(&card);
        window.set_child(Some(&backdrop));

        let css = gtk::CssProvider::new();
        gtk::style_context_add_provider_for_display(
            &gdk::Display::default().expect("Wayland/X11 display available"),
            &css,
            gtk::STYLE_PROVIDER_PRIORITY_USER + 1,
        );

        let app_window = Rc::new(Self {
            window,
            css,
            api,
            active_user_id,
            chat_page,
            schedule_page,
            settings_page,
            _top_bar: top_bar,
            hidden_at: Cell::new(None),
        });
        *self_weak.borrow_mut() = Rc::downgrade(&app_window);

        // Live WebSocket stream for calendar events (`/ws/events`): keeps the
        // Schedule view updated in real time across desktop and mobile clients.
        {
            let (tx, rx) = mpsc::channel::<String>();
            bar_socket::spawn_ws_stream(
                "/ws/events",
                move |raw| {
                    let _ = tx.send(raw);
                },
                || {},
            );

            let rx = Arc::new(Mutex::new(rx));
            let schedule = app_window.schedule_page.clone();
            glib::spawn_future_local(async move {
                loop {
                    let rx_clone = rx.clone();
                    let next = gio::spawn_blocking(move || rx_clone.lock().ok()?.recv().ok()).await;
                    let Ok(Some(raw)) = next else {
                        break;
                    };
                    if let Some(events) = parse_events_ws_payload(&raw) {
                        schedule.update_events(events);
                    }
                }
            });
        }

        // Escape closes the inline PDF picker first if open, otherwise hides Kumo
        {
            let keys = gtk::EventControllerKey::new();
            keys.set_propagation_phase(gtk::PropagationPhase::Capture);
            let w = app_window.clone();
            keys.connect_key_pressed(move |_, key, _, _| {
                if key == gdk::Key::Escape {
                    if w.chat_page.close_pdf_picker_if_open() {
                        return glib::Propagation::Stop;
                    }
                    w.hide();
                    w.hidden_at.set(Some(Instant::now()));
                    glib::Propagation::Stop
                } else {
                    glib::Propagation::Proceed
                }
            });
            app_window.window.add_controller(keys);
        }

        // Clicking outside the card on the transparent backdrop hides the popup
        // (hovering outside does NOT steal focus or close Kumo).
        {
            let click_outside = gtk::GestureClick::new();
            click_outside.set_button(0);
            let w = app_window.clone();
            let card_ref = card.clone();
            let backdrop_ref = backdrop.clone();
            click_outside.connect_pressed(move |_, _, x, y| {
                let inside_card = card_ref
                    .compute_bounds(&backdrop_ref)
                    .is_some_and(|rect| {
                        rect.contains_point(&gtk::graphene::Point::new(x as f32, y as f32))
                    });
                if !inside_card {
                    w.hide();
                    w.hidden_at.set(Some(Instant::now()));
                }
            });
            backdrop.add_controller(click_outside);
        }

        app_window
    }

    pub fn toggle(self: &Rc<Self>) {
        let just_hid = self
            .hidden_at
            .take()
            .is_some_and(|t| t.elapsed() < Duration::from_millis(400));
        if self.window.is_visible() {
            self.hide();
        } else if !just_hid {
            self.show();
        }
    }

    pub fn hide(&self) {
        self.window.set_visible(false);
    }

    pub fn show(self: &Rc<Self>) {
        self.load_css();
        self.window.present();
        self.chat_page.focus_input();
        self.refresh_from_backend(true);
    }

    /// Fetches the active user, tasks, and events from the Go backend without blocking GTK.
    /// When `trigger_context_sync` is true (on popup open), also runs Kumo's on-open
    /// 30-day ContextFeed sync.
    pub fn refresh_from_backend(self: &Rc<Self>, trigger_context_sync: bool) {
        let api = self.api.clone();
        let cached_uid = self.active_user_id.get();
        let win = self.clone();

        glib::spawn_future_local(async move {
            let result = gio::spawn_blocking(move || {
                let user = match cached_uid {
                    Some(id) => api.get_user(id)?,
                    None => api.ensure_default_user()?,
                };
                let tasks = api.get_user_tasks(user.id)?;
                let events = api.get_user_events(user.id)?;
                let settings = api.get_user_settings(user.id).ok();
                Ok::<_, crate::api::ApiError>((user, tasks, events, settings))
            })
            .await;

            match result {
                Ok(Ok((user, tasks, events, settings))) => {
                    win.active_user_id.set(Some(user.id));
                    if let Some(s) = settings {
                        win.settings_page.apply_settings(&s);
                    }
                    win.chat_page.set_status_hint(&format!(
                        "Connected · {} ({} tasks, {} events)",
                        user.name,
                        tasks.len(),
                        events.len()
                    ));
                    win.schedule_page.set_schedule_data(events, tasks);
                    if trigger_context_sync {
                        win.chat_page.sync_context_on_open(user.id, false);
                    }
                }
                Ok(Err(_)) | Err(_) => {
                    win.chat_page
                        .set_status_hint("Offline · backend unreachable");
                }
            }
        });
    }

    fn load_css(&self) {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/style.css");
        let css = std::fs::read_to_string(path)
            .unwrap_or_else(|_| include_str!("../../style.css").to_string());
        self.css.load_from_string(&css);
    }
}
