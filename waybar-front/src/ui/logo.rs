//! Kumo pixel-art cloud logo widget (`assets/kumo-logo.png`).
//!
//! Decodes the PNG via `gdk::Texture` into a Cairo `ImageSurface` and renders
//! it inside a fixed-size `DrawingArea` with nearest-neighbor filtering so
//! pixel art stays sharp and never inflates parent grid columns.

use gtk::prelude::*;
use gtk::{cairo, gdk, glib};

const LOGO_BYTES: &[u8] = include_bytes!("../../assets/kumo-logo.png");

pub struct KumoLogo {
    root: gtk::Box,
}

impl KumoLogo {
    pub fn new(width: i32, height: i32) -> Self {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.add_css_class("kumo-logo-wrap");
        root.set_halign(gtk::Align::Center);
        root.set_valign(gtk::Align::Center);

        if let Some(surface) = load_logo_surface() {
            let area = gtk::DrawingArea::new();
            area.add_css_class("kumo-logo");
            area.set_content_width(width);
            area.set_content_height(height);
            area.set_draw_func(move |_area, cr, w, h| {
                let sw = surface.width() as f64;
                let sh = surface.height() as f64;
                if sw <= 0.0 || sh <= 0.0 {
                    return;
                }
                let scale = (w as f64 / sw).min(h as f64 / sh);
                let dx = (w as f64 - sw * scale) * 0.5;
                let dy = (h as f64 - sh * scale) * 0.5;
                cr.translate(dx, dy);
                cr.scale(scale, scale);
                let pattern = cairo::SurfacePattern::create(&surface);
                pattern.set_filter(cairo::Filter::Nearest);
                if cr.set_source(&pattern).is_ok() {
                    let _ = cr.paint();
                }
            });
            root.append(&area);
        } else {
            let fallback = gtk::Label::new(Some("☁ Kumo"));
            fallback.add_css_class("kumo-logo-fallback");
            root.append(&fallback);
        }

        Self { root }
    }

    pub fn widget(&self) -> &gtk::Box {
        &self.root
    }
}

fn load_logo_surface() -> Option<cairo::ImageSurface> {
    let texture = gdk::Texture::from_bytes(&glib::Bytes::from_static(LOGO_BYTES)).ok()?;
    let w = texture.width();
    let h = texture.height();
    let stride = cairo::Format::ARgb32.stride_for_width(w as u32).ok()? as usize;
    let mut data = vec![0u8; stride * h as usize];
    texture.download(&mut data, stride);
    cairo::ImageSurface::create_for_data(data, cairo::Format::ARgb32, w, h, stride as i32).ok()
}
