//! Main Kumo popup window:
//! - Layer-shell overlay anchored under the Waybar date pill
//! - Single shared `TopBar` (`Chat | Schedule` + Settings toggle)
//! - `gtk::Stack` switching cleanly between `ChatPage` and `SchedulePage`
//! - Background sync with the Go backend via `ApiClient`

use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::api::ApiClient;
use crate::model::Page;
use crate::ui::chat_page::ChatPage;
use crate::ui::schedule_page::SchedulePage;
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
    _top_bar: TopBar,
    hidden_at: Cell<Option<Instant>>,
}

impl AppWindow {
    pub fn new(app: &gtk::Application) -> Rc<Self> {
        let window = gtk::ApplicationWindow::builder()
            .application(app)
            .title("Kumo")
            .default_width(WINDOW_WIDTH)
            .default_height(WINDOW_HEIGHT)
            .resizable(false)
            .build();
        window.add_css_class("kumo");

        window.init_layer_shell();
        window.set_namespace(Some("kumo"));
        window.set_layer(Layer::Overlay);
        window.set_anchor(Edge::Top, true);
        window.set_anchor(Edge::Left, true);
        window.set_margin(Edge::Top, 8);
        window.set_margin(Edge::Left, 14);
        window.set_keyboard_mode(KeyboardMode::OnDemand);

        let card = gtk::Box::new(gtk::Orientation::Vertical, 14);
        card.add_css_class("kumo-card");
        card.set_size_request(WINDOW_WIDTH, WINDOW_HEIGHT);

        let stack = gtk::Stack::new();
        stack.set_transition_type(gtk::StackTransitionType::Crossfade);
        stack.set_transition_duration(160);
        stack.set_vexpand(true);
        stack.set_hexpand(true);

        let api = ApiClient::from_env();
        let active_user_id = Rc::new(Cell::new(None));
        let schedule_page = SchedulePage::new();

        let sync_from_backend: Rc<dyn Fn()> = {
            let api = api.clone();
            let user_cell = active_user_id.clone();
            let schedule_page = schedule_page.clone();
            // Chat status label is updated after ChatPage construction via a weak hook;
            // keep this sync focused on refreshing SchedulePage when proposals are saved.
            Rc::new(move || {
                let api = api.clone();
                let user_cell = user_cell.clone();
                let cached_uid = user_cell.get();
                let schedule_page = schedule_page.clone();
                glib::spawn_future_local(async move {
                    let result = gio::spawn_blocking(move || {
                        let uid = match cached_uid {
                            Some(id) => id,
                            None => api.ensure_default_user()?.id,
                        };
                        let events = api.get_user_events(uid)?;
                        Ok::<(u64, Vec<_>), crate::api::ApiError>((uid, events))
                    })
                    .await;
                    if let Ok(Ok((uid, events))) = result {
                        user_cell.set(Some(uid));
                        schedule_page.set_events(events);
                    }
                });
            })
        };

        let chat_page = ChatPage::new(api.clone(), active_user_id.clone(), {
            let sync = sync_from_backend.clone();
            move || sync()
        });

        stack.add_named(chat_page.widget(), Some(Page::Chat.stack_name()));
        stack.add_named(schedule_page.widget(), Some(Page::Schedule.stack_name()));
        stack.set_visible_child_name(Page::Chat.stack_name());

        // One shared TopBar instance used for both Chat and Schedule pages
        let top_bar = {
            let stack = stack.clone();
            let sync = sync_from_backend.clone();
            TopBar::new(Page::Chat, move |page| {
                stack.set_visible_child_name(page.stack_name());
                if page == Page::Schedule {
                    sync();
                }
            })
        };

        card.append(top_bar.widget());
        card.append(&stack);
        window.set_child(Some(&card));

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
            _top_bar: top_bar,
            hidden_at: Cell::new(None),
        });

        // Escape hides the popup
        {
            let keys = gtk::EventControllerKey::new();
            let w = app_window.clone();
            keys.connect_key_pressed(move |_, key, _, _| {
                if key == gdk::Key::Escape {
                    w.hide();
                    glib::Propagation::Stop
                } else {
                    glib::Propagation::Proceed
                }
            });
            app_window.window.add_controller(keys);
        }

        // Clicking outside hides the popup
        {
            let w = app_window.clone();
            app_window.window.connect_is_active_notify(move |win| {
                if !win.is_active() && win.is_visible() {
                    w.hide();
                    w.hidden_at.set(Some(Instant::now()));
                }
            });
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
        self.refresh_from_backend();
    }

    /// Fetches the active user, tasks, and events from the Go backend without blocking GTK.
    fn refresh_from_backend(self: &Rc<Self>) {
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
                Ok::<_, crate::api::ApiError>((user, tasks, events))
            })
            .await;

            match result {
                Ok(Ok((user, tasks, events))) => {
                    win.active_user_id.set(Some(user.id));
                    win.chat_page.set_status_hint(&format!(
                        "Connected · {} ({} tasks, {} events)",
                        user.name,
                        tasks.len(),
                        events.len()
                    ));
                    win.schedule_page.set_events(events);
                }
                Ok(Err(_)) | Err(_) => {
                    win.chat_page
                        .set_status_hint("Offline · showing placeholder data");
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
