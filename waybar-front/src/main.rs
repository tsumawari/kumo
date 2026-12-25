//! Kumo Waybar frontend (Rust + GTK4 + gtk4-layer-shell).
//!
//! Single-instance popup triggered from the Waybar date pill:
//! - `kumo-front`       -> toggle visibility (first run starts and shows it)
//! - `kumo-front hide`  -> hide the popup if running

mod api;
mod bar_socket;
mod context;
mod llm;
mod model;
mod pdf;
mod profile;
mod secrets;
mod ui;

use gtk::prelude::*;
use gtk::{gio, glib};

const APP_ID: &str = "dev.kumo.Front";

fn main() -> glib::ExitCode {
    // Load `~/.config/kumo/secrets` (`KEY=value`) before any threads or GTK start.
    // SAFETY: single-threaded process startup.
    unsafe {
        secrets::load_into_env();
    }

    let args: Vec<String> = std::env::args().collect();
    if matches!(args.get(1).map(String::as_str), Some("bar-daemon")) {
        bar_socket::run_bar_daemon();
    }

    // Use Cairo (wl_shm) by default so GTK4 layer surfaces render reliably
    // across both monitors on hybrid AMD/NVIDIA setups (avoids Vulkan dmabuf blackouts).
    if std::env::var_os("GSK_RENDERER").is_none() {
        // SAFETY: called at startup before any threads or GTK initialization.
        unsafe {
            std::env::set_var("GSK_RENDERER", "cairo");
        }
    }

    // Route `gtk::FileDialog` through `xdg-desktop-portal` (`org.freedesktop.portal.FileChooser`)
    // so non-Nix-wrapped builds don't crash looking for `org.gtk.gtk4.Settings.FileChooser`.
    if std::env::var_os("GDK_DEBUG").is_none() {
        // SAFETY: called at startup before any threads or GTK initialization.
        unsafe {
            std::env::set_var("GDK_DEBUG", "portals");
        }
    }

    let app = gtk::Application::builder().application_id(APP_ID).build();

    if matches!(args.get(1).map(String::as_str), Some("hide")) {
        if app.register(None::<&gio::Cancellable>).is_ok() && app.is_remote() {
            app.activate_action("hide", None);
            if let Some(bus) = app.dbus_connection() {
                let _ = bus.flush_sync(None::<&gio::Cancellable>);
            }
        }
        std::process::exit(0);
    }

    app.connect_startup(|app| {
        // Keep the process alive while hidden so subsequent clicks open instantly.
        std::mem::forget(app.hold());
        let window = ui::AppWindow::new(app);

        let hide = gio::SimpleAction::new("hide", None);
        let w = window.clone();
        hide.connect_activate(move |_, _| w.hide());
        app.add_action(&hide);

        let w = window.clone();
        app.connect_activate(move |_| w.toggle());
    });

    app.run_with_args(&[std::env::args().next().unwrap_or_default()])
}
