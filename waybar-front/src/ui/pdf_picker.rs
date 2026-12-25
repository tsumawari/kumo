//! In-app frosted-glass PDF file picker overlay rendered directly inside Kumo.
//!
//! Because Kumo runs as a `gtk4-layer-shell` `Layer::Overlay` surface with
//! `KeyboardMode::Exclusive`, an external `xdg-desktop-portal` window would
//! force Kumo to hide and lose focus. Rendering the picker as an inline
//! overlay inside Kumo keeps Kumo open and focused the entire time.

use gtk::prelude::*;
use gtk::{gdk, glib, pango};
use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;

pub struct PdfPicker {
    scrim: gtk::Box,
    path_label: gtk::Label,
    up_btn: gtk::Button,
    filter_entry: gtk::Entry,
    list_box: gtk::ListBox,
    status_label: gtk::Label,
    current_dir: RefCell<PathBuf>,
    visible_entries: RefCell<Vec<PickerEntry>>,
    on_select: Rc<dyn Fn(PathBuf)>,
    on_close: Rc<dyn Fn()>,
}

#[derive(Clone, Debug)]
struct PickerEntry {
    path: PathBuf,
    name: String,
    is_dir: bool,
    size_bytes: u64,
    modified: Option<SystemTime>,
}

impl PdfPicker {
    pub fn new<FSelect, FClose>(on_select: FSelect, on_close: FClose) -> Rc<Self>
    where
        FSelect: Fn(PathBuf) + 'static,
        FClose: Fn() + 'static,
    {
        let scrim = gtk::Box::new(gtk::Orientation::Vertical, 0);
        scrim.add_css_class("pdf-picker-scrim");
        scrim.set_hexpand(true);
        scrim.set_vexpand(true);
        scrim.set_visible(false);

        let modal = gtk::Box::new(gtk::Orientation::Vertical, 10);
        modal.add_css_class("pdf-picker-modal");
        modal.set_halign(gtk::Align::Center);
        modal.set_valign(gtk::Align::Center);
        modal.set_hexpand(true);
        modal.set_vexpand(true);
        modal.set_size_request(560, 420);

        // ── Header: title + close button ────────────────────────────────────
        let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        header.add_css_class("pdf-picker-header");

        let title = gtk::Label::builder()
            .label("Attach PDF")
            .xalign(0.0)
            .hexpand(true)
            .build();
        title.add_css_class("pdf-picker-title");

        let close_btn = gtk::Button::with_label("×");
        close_btn.add_css_class("pdf-picker-close");
        close_btn.set_tooltip_text(Some("Close (Esc)"));
        close_btn.set_cursor_from_name(Some("pointer"));

        header.append(&title);
        header.append(&close_btn);

        // ── Quick-access folder shortcuts ───────────────────────────────────
        let shortcuts_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        shortcuts_row.add_css_class("pdf-picker-shortcuts");

        // ── Path navigation bar (Up button + current path) ──────────────────
        let nav_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        nav_row.add_css_class("pdf-picker-nav");

        let up_btn = gtk::Button::with_label("↑ Up");
        up_btn.add_css_class("pdf-picker-up");
        up_btn.set_cursor_from_name(Some("pointer"));

        let path_label = gtk::Label::builder()
            .xalign(0.0)
            .hexpand(true)
            .ellipsize(pango::EllipsizeMode::Start)
            .build();
        path_label.add_css_class("pdf-picker-path");

        nav_row.append(&up_btn);
        nav_row.append(&path_label);

        // ── Filter entry ────────────────────────────────────────────────────
        let filter_entry = gtk::Entry::builder()
            .placeholder_text("Filter folders or PDFs…  (Enter to open/attach)")
            .hexpand(true)
            .build();
        filter_entry.add_css_class("pdf-picker-filter");

        // ── Scrollable file & directory list ────────────────────────────────
        let list_box = gtk::ListBox::new();
        list_box.add_css_class("pdf-picker-list");
        list_box.set_selection_mode(gtk::SelectionMode::None);
        list_box.set_activate_on_single_click(true);

        let scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&list_box)
            .build();
        scroll.add_css_class("kumo-scroll");
        scroll.add_css_class("pdf-picker-scroll");

        let status_label = gtk::Label::builder()
            .label("")
            .xalign(0.0)
            .ellipsize(pango::EllipsizeMode::End)
            .build();
        status_label.add_css_class("pdf-picker-status");

        modal.append(&header);
        modal.append(&shortcuts_row);
        modal.append(&nav_row);
        modal.append(&filter_entry);
        modal.append(&scroll);
        modal.append(&status_label);
        scrim.append(&modal);

        let initial_dir = default_start_dir();

        let picker = Rc::new(Self {
            scrim: scrim.clone(),
            path_label,
            up_btn: up_btn.clone(),
            filter_entry: filter_entry.clone(),
            list_box: list_box.clone(),
            status_label,
            current_dir: RefCell::new(initial_dir),
            visible_entries: RefCell::new(Vec::new()),
            on_select: Rc::new(on_select),
            on_close: Rc::new(on_close),
        });

        // Populate quick-access shortcut pills for existing standard folders
        for (label, dir) in quick_shortcuts() {
            let btn = gtk::Button::with_label(label);
            btn.add_css_class("pdf-picker-shortcut");
            btn.set_cursor_from_name(Some("pointer"));
            let p = picker.clone();
            btn.connect_clicked(move |_| {
                p.navigate_to(dir.clone());
            });
            shortcuts_row.append(&btn);
        }

        // Close button
        {
            let p = picker.clone();
            close_btn.connect_clicked(move |_| p.close());
        }

        // Clicking scrim outside the modal card closes only the PDF picker
        {
            let click = gtk::GestureClick::new();
            click.set_button(0);
            let p = picker.clone();
            let modal_ref = modal.clone();
            let scrim_ref = scrim.clone();
            click.connect_pressed(move |_, _, x, y| {
                let inside = modal_ref
                    .compute_bounds(&scrim_ref)
                    .is_some_and(|rect| {
                        rect.contains_point(&gtk::graphene::Point::new(x as f32, y as f32))
                    });
                if !inside {
                    p.close();
                }
            });
            scrim.add_controller(click);
        }

        // Up button
        {
            let p = picker.clone();
            up_btn.connect_clicked(move |_| {
                let parent = p.current_dir.borrow().parent().map(Path::to_path_buf);
                if let Some(dir) = parent {
                    p.navigate_to(dir);
                }
            });
        }

        // Filter entry typing & Enter activation
        {
            let p = picker.clone();
            filter_entry.connect_changed(move |_| p.refresh_list());
        }
        {
            let p = picker.clone();
            filter_entry.connect_activate(move |_| {
                let entries = p.visible_entries.borrow();
                // Prefer first matching PDF; fall back to first matching folder
                let target = entries
                    .iter()
                    .find(|e| !e.is_dir)
                    .or_else(|| entries.first())
                    .cloned();
                drop(entries);
                if let Some(entry) = target {
                    p.activate_entry(&entry);
                }
            });
        }

        // Backspace in empty filter navigates up one directory
        {
            let keys = gtk::EventControllerKey::new();
            let p = picker.clone();
            keys.connect_key_pressed(move |_, key, _, _| {
                if key == gdk::Key::BackSpace && p.filter_entry.text().is_empty() {
                    let parent = p.current_dir.borrow().parent().map(Path::to_path_buf);
                    if let Some(dir) = parent {
                        p.navigate_to(dir);
                        return glib::Propagation::Stop;
                    }
                }
                glib::Propagation::Proceed
            });
            filter_entry.add_controller(keys);
        }

        // Row click
        {
            let p = picker.clone();
            list_box.connect_row_activated(move |_, row| {
                let idx = row.index();
                if idx < 0 {
                    return;
                }
                let maybe = p.visible_entries.borrow().get(idx as usize).cloned();
                if let Some(entry) = maybe {
                    p.activate_entry(&entry);
                }
            });
        }

        picker
    }

    pub fn widget(&self) -> &gtk::Box {
        &self.scrim
    }

    pub fn is_open(&self) -> bool {
        self.scrim.is_visible()
    }

    pub fn open(&self) {
        self.filter_entry.set_text("");
        self.refresh_list();
        self.scrim.set_visible(true);
        self.filter_entry.grab_focus();
    }

    pub fn close(&self) {
        if !self.scrim.is_visible() {
            return;
        }
        self.scrim.set_visible(false);
        (self.on_close)();
    }

    fn navigate_to(&self, dir: PathBuf) {
        *self.current_dir.borrow_mut() = dir;
        self.filter_entry.set_text("");
        self.refresh_list();
        self.filter_entry.grab_focus();
    }

    fn activate_entry(&self, entry: &PickerEntry) {
        if entry.is_dir {
            self.navigate_to(entry.path.clone());
        } else {
            let selected = entry.path.clone();
            self.scrim.set_visible(false);
            (self.on_select)(selected);
            (self.on_close)();
        }
    }

    fn refresh_list(&self) {
        while let Some(child) = self.list_box.first_child() {
            self.list_box.remove(&child);
        }

        let dir = self.current_dir.borrow().clone();
        self.path_label.set_label(&display_path(&dir));
        self.up_btn.set_sensitive(dir.parent().is_some());

        let query = self.filter_entry.text().trim().to_lowercase();
        let show_hidden = query.starts_with('.');

        let read_dir = match fs::read_dir(&dir) {
            Ok(rd) => rd,
            Err(err) => {
                self.visible_entries.borrow_mut().clear();
                self.status_label
                    .set_label(&format!("Cannot read folder: {err}"));
                return;
            }
        };

        let mut dirs = Vec::new();
        let mut pdfs = Vec::new();

        for item in read_dir.flatten() {
            let path = item.path();
            let name = item.file_name().to_string_lossy().to_string();
            if !show_hidden && name.starts_with('.') {
                continue;
            }
            if !query.is_empty() && !name.to_lowercase().contains(&query) {
                continue;
            }

            let Ok(meta) = fs::metadata(&path) else {
                continue;
            };
            if meta.is_dir() {
                dirs.push(PickerEntry {
                    path,
                    name,
                    is_dir: true,
                    size_bytes: 0,
                    modified: meta.modified().ok(),
                });
            } else if meta.is_file() && is_pdf_path(&path) {
                pdfs.push(PickerEntry {
                    path,
                    name,
                    is_dir: false,
                    size_bytes: meta.len(),
                    modified: meta.modified().ok(),
                });
            }
        }

        // Folders alphabetically; PDFs newest-first so freshly downloaded PDFs appear on top
        dirs.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        pdfs.sort_by(|a, b| {
            b.modified
                .cmp(&a.modified)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });

        let pdf_count = pdfs.len();
        let dir_count = dirs.len();

        let mut combined = Vec::with_capacity(dir_count + pdf_count);
        combined.extend(pdfs);
        combined.extend(dirs);

        if combined.is_empty() {
            let msg = if query.is_empty() {
                "No PDF files or subfolders here."
            } else {
                "No matching PDFs or folders."
            };
            let empty = gtk::Label::new(Some(msg));
            empty.add_css_class("pdf-picker-empty");
            empty.set_margin_top(28);
            empty.set_margin_bottom(28);
            let row = gtk::ListBoxRow::new();
            row.set_activatable(false);
            row.set_selectable(false);
            row.set_child(Some(&empty));
            self.list_box.append(&row);
        } else {
            for entry in &combined {
                self.list_box.append(&build_entry_row(entry));
            }
        }

        *self.visible_entries.borrow_mut() = combined;
        self.status_label.set_label(&format!(
            "{pdf_count} PDF(s) · {dir_count} folder(s) — click a PDF to attach"
        ));
    }
}

fn build_entry_row(entry: &PickerEntry) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.add_css_class("pdf-picker-row");
    row.set_cursor_from_name(Some("pointer"));

    let line = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    line.add_css_class("pdf-picker-row-inner");

    let badge = gtk::Label::new(Some(if entry.is_dir { "DIR" } else { "PDF" }));
    badge.add_css_class("pdf-picker-badge");
    badge.add_css_class(if entry.is_dir {
        "pdf-picker-badge-dir"
    } else {
        "pdf-picker-badge-pdf"
    });

    let name = gtk::Label::builder()
        .label(&entry.name)
        .xalign(0.0)
        .hexpand(true)
        .ellipsize(pango::EllipsizeMode::Middle)
        .build();
    name.add_css_class("pdf-picker-name");

    line.append(&badge);
    line.append(&name);

    if !entry.is_dir {
        let meta = gtk::Label::new(Some(&format_size(entry.size_bytes)));
        meta.add_css_class("pdf-picker-meta");
        line.append(&meta);
    } else {
        let arrow = gtk::Label::new(Some("›"));
        arrow.add_css_class("pdf-picker-arrow");
        line.append(&arrow);
    }

    row.set_child(Some(&line));
    row
}

fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn default_start_dir() -> PathBuf {
    let home = home_dir();
    let downloads = home.join("Downloads");
    if downloads.is_dir() {
        downloads
    } else {
        home
    }
}

fn quick_shortcuts() -> Vec<(&'static str, PathBuf)> {
    let home = home_dir();
    let candidates = [
        ("Downloads", home.join("Downloads")),
        ("Documents", home.join("Documents")),
        ("Desktop", home.join("Desktop")),
        ("Home", home),
    ];
    candidates
        .into_iter()
        .filter(|(_, p)| p.is_dir())
        .collect()
}

fn display_path(path: &Path) -> String {
    let home = home_dir();
    if let Ok(rel) = path.strip_prefix(&home) {
        if rel.as_os_str().is_empty() {
            "~".to_string()
        } else {
            format!("~/{}", rel.display())
        }
    } else {
        path.display().to_string()
    }
}

pub fn is_pdf_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}

pub fn format_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_pdf_extensions_case_insensitively() {
        assert!(is_pdf_path(Path::new("syllabus.pdf")));
        assert!(is_pdf_path(Path::new("/tmp/NOTES.PDF")));
        assert!(!is_pdf_path(Path::new("notes.txt")));
        assert!(!is_pdf_path(Path::new("pdf")));
    }

    #[test]
    fn formats_human_readable_file_sizes() {
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(2048), "2 KB");
        assert_eq!(format_size(1_572_864), "1.5 MB");
    }
}
