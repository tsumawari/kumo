//! Reusable subdivided-column calendar grid used by all 3 Schedule modes:
//! - Daily:   7 day columns, cut vertically into 24 hours
//! - Weekly:  4 week columns (1 month), cut vertically into 7 days
//! - Monthly: 12 month columns (1 year), cut vertically into 4 weeks

use gtk::cairo;
use gtk::glib;
use gtk::prelude::*;
use std::cell::RefCell;
use std::f64::consts::FRAC_PI_2;
use std::rc::Rc;

use crate::model::CalendarSpec;

const RULER_WIDTH: f64 = 52.0;
const COL_GAP: f64 = 8.0;
const TOP_PAD: f64 = 6.0;
const BOTTOM_PAD: f64 = 10.0;

pub struct CalendarGrid {
    root: gtk::Box,
    header_cols: gtk::Box,
    scroller: gtk::ScrolledWindow,
    canvas: gtk::DrawingArea,
    spec: Rc<RefCell<CalendarSpec>>,
}

impl CalendarGrid {
    pub fn new(initial: CalendarSpec) -> Rc<Self> {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
        root.add_css_class("calendar-grid");
        root.set_vexpand(true);
        root.set_hexpand(true);

        // Header row aligned with the canvas columns (left spacer = ruler width)
        let header_row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        header_row.add_css_class("calendar-header-row");

        let ruler_spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        ruler_spacer.set_size_request(RULER_WIDTH as i32, -1);

        let header_cols = gtk::Box::new(gtk::Orientation::Horizontal, COL_GAP as i32);
        header_cols.set_homogeneous(true);
        header_cols.set_hexpand(true);

        header_row.append(&ruler_spacer);
        header_row.append(&header_cols);

        let canvas = gtk::DrawingArea::new();
        canvas.add_css_class("calendar-canvas");
        canvas.set_hexpand(true);
        canvas.set_vexpand(true);

        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vscrollbar_policy(gtk::PolicyType::Automatic)
            .vexpand(true)
            .hexpand(true)
            .child(&canvas)
            .build();
        scroller.add_css_class("kumo-scroll");

        root.append(&header_row);
        root.append(&scroller);

        let spec = Rc::new(RefCell::new(initial));
        {
            let spec_ref = spec.clone();
            canvas.set_draw_func(move |_area, cr, width, height| {
                let s = spec_ref.borrow();
                draw_calendar(cr, width as f64, height as f64, &s);
            });
        }

        let grid = Rc::new(Self {
            root,
            header_cols,
            scroller,
            canvas,
            spec,
        });

        grid.rebuild_chrome();
        grid
    }

    pub fn widget(&self) -> &gtk::Box {
        &self.root
    }

    pub fn set_spec(&self, new_spec: CalendarSpec) {
        *self.spec.borrow_mut() = new_spec;
        self.rebuild_chrome();
    }

    fn rebuild_chrome(&self) {
        while let Some(child) = self.header_cols.first_child() {
            self.header_cols.remove(&child);
        }

        let (height, scroll_target) = {
            let s = self.spec.borrow();
            let compact = s.columns.len() >= 10;

            for col in &s.columns {
                let cell = gtk::Box::new(gtk::Orientation::Vertical, 1);
                cell.add_css_class("cal-col-header");
                if col.is_current {
                    cell.add_css_class("current");
                }
                if compact {
                    cell.add_css_class("compact");
                }

                let main = gtk::Label::new(Some(&col.header));
                main.add_css_class("cal-col-title");
                cell.append(&main);

                if !compact && !col.subheader.is_empty() {
                    let sub = gtk::Label::new(Some(&col.subheader));
                    sub.add_css_class("cal-col-sub");
                    cell.append(&sub);
                }

                self.header_cols.append(&cell);
            }

            let total_h = (s.units_per_column as f64 * s.row_height + TOP_PAD + BOTTOM_PAD) as i32;
            let scroll_y = (s.initial_scroll_unit * s.row_height).max(0.0);
            (total_h, scroll_y)
        };

        self.canvas.set_content_height(height);
        self.canvas.queue_draw();

        let adj = self.scroller.vadjustment();
        glib::idle_add_local_once(move || {
            adj.set_value(scroll_target);
        });
    }
}

fn draw_calendar(cr: &cairo::Context, width: f64, height: f64, spec: &CalendarSpec) {
    let n_cols = spec.columns.len();
    if n_cols == 0 || spec.units_per_column == 0 {
        return;
    }

    let grid_left = RULER_WIDTH;
    let grid_width = (width - grid_left - 2.0).max(1.0);
    let col_w = ((grid_width - COL_GAP * (n_cols.saturating_sub(1) as f64)) / n_cols as f64)
        .max(20.0);

    let grid_top = TOP_PAD;
    let grid_h = (spec.units_per_column as f64 * spec.row_height)
        .max(height - TOP_PAD - BOTTOM_PAD);
    let unit_h = grid_h / spec.units_per_column as f64;
    let compact = n_cols >= 10;

    // 1. Left sub-time unit ruler labels
    cr.select_font_face("SN Pro", cairo::FontSlant::Normal, cairo::FontWeight::Bold);
    cr.set_font_size(11.0);
    for (idx, label) in spec.unit_labels.iter().enumerate() {
        let y = grid_top + idx as f64 * unit_h;
        cr.set_source_rgba(0.09, 0.20, 0.30, 0.72);
        if let Ok(ext) = cr.text_extents(label) {
            let tx = (grid_left - 10.0 - ext.width()).max(2.0);
            let ty = if spec.units_per_column >= 12 {
                // Hourly ruler: sit near the top line of each hour slot
                y + 12.0
            } else {
                // Day / Week ruler: vertically centered inside each slice
                y + unit_h * 0.5 + ext.height() * 0.35
            };
            cr.move_to(tx, ty);
            let _ = cr.show_text(label);
        }
    }

    // 2. Column cards, horizontal sub-unit slices, and event bars / deadline lines
    for (c_idx, col) in spec.columns.iter().enumerate() {
        let x = grid_left + c_idx as f64 * (col_w + COL_GAP);
        let radius = if compact { 10.0 } else { 14.0 };

        // Column glass fill
        rounded_rect(cr, x, grid_top, col_w, grid_h, radius);
        if col.is_current {
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.26);
        } else {
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.14);
        }
        let _ = cr.fill_preserve();

        // Clip interior to the rounded column for crisp sub-unit lines & event bars
        let _ = cr.save();
        cr.clip();

        // Horizontal sub-time unit dividers (hours / days / weeks)
        cr.set_line_width(1.0);
        for u in 1..spec.units_per_column {
            let y = (grid_top + u as f64 * unit_h).round() + 0.5;
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.42);
            cr.move_to(x, y);
            cr.line_to(x + col_w, y);
            let _ = cr.stroke();
        }

        // Event bars positioned proportionally across [start, end]
        for ev in &col.blocks {
            let start = ev.start.clamp(0.0, spec.units_per_column as f64);
            let end = ev.end.clamp(start + 0.15, spec.units_per_column as f64);
            let pad_x = if compact { 3.0 } else { 6.0 };
            let ex = x + pad_x;
            let ew = (col_w - pad_x * 2.0).max(8.0);
            let ey = grid_top + start * unit_h + 2.0;
            let eh = ((end - start) * unit_h - 4.0).max(16.0);

            let ((fr, fg, fb, fa), (sr, sg, sb)) = ev.tone.rgba();
            rounded_rect(cr, ex, ey, ew, eh, if compact { 6.0 } else { 9.0 });
            cr.set_source_rgba(fr, fg, fb, fa);
            let _ = cr.fill();

            // Left vertical accent stripe (echoing the vertical marker bar in the sketch)
            rounded_rect(cr, ex + 2.0, ey + 3.0, 3.5, (eh - 6.0).max(6.0), 2.0);
            cr.set_source_rgba(sr, sg, sb, 0.95);
            let _ = cr.fill();

            // Clipped event text
            let _ = cr.save();
            rounded_rect(cr, ex, ey, ew, eh, if compact { 6.0 } else { 9.0 });
            cr.clip();

            cr.set_source_rgba(1.0, 1.0, 1.0, 0.98);
            cr.select_font_face("SN Pro", cairo::FontSlant::Normal, cairo::FontWeight::Bold);
            cr.set_font_size(if compact { 10.0 } else { 11.5 });
            cr.move_to(ex + 9.0, ey + 15.0);
            let _ = cr.show_text(&ev.title);

            if !compact && eh >= 32.0 && !ev.subtitle.is_empty() {
                cr.set_source_rgba(1.0, 1.0, 1.0, 0.82);
                cr.select_font_face(
                    "SN Pro",
                    cairo::FontSlant::Normal,
                    cairo::FontWeight::Normal,
                );
                cr.set_font_size(10.0);
                cr.move_to(ex + 9.0, ey + 28.0);
                let _ = cr.show_text(&ev.subtitle);
            }
            let _ = cr.restore();
        }

        // Task deadline lines (thin horizontal line + small dot + compact label)
        for dl in &col.deadlines {
            let pos = dl.unit_pos.clamp(0.02, spec.units_per_column as f64 - 0.02);
            let dy = grid_top + pos * unit_h;
            let (lr, lg, lb) = if dl.priority >= 8 {
                (0.86, 0.24, 0.24) // urgent coral-red
            } else if dl.priority >= 5 {
                (0.88, 0.49, 0.14) // warm amber
            } else {
                (0.16, 0.56, 0.52) // calm teal
            };

            cr.set_source_rgba(lr, lg, lb, 0.94);
            cr.set_line_width(2.0);
            cr.move_to(x + 4.0, dy);
            cr.line_to(x + col_w - 4.0, dy);
            let _ = cr.stroke();

            cr.arc(x + 7.0, dy, 3.0, 0.0, std::f64::consts::TAU);
            let _ = cr.fill();

            if !compact {
                let _ = cr.save();
                cr.select_font_face("SN Pro", cairo::FontSlant::Normal, cairo::FontWeight::Bold);
                cr.set_font_size(9.5);
                let label = format!("⚑ {}", dl.title);
                let text_w = cr
                    .text_extents(&label)
                    .map(|e| e.width())
                    .unwrap_or(40.0)
                    .min(col_w - 18.0);
                let pill_x = x + 12.0;
                let pill_y = (dy - 14.0).max(grid_top + 2.0);
                rounded_rect(cr, pill_x, pill_y, text_w + 8.0, 13.0, 4.0);
                cr.set_source_rgba(lr, lg, lb, 0.90);
                let _ = cr.fill();

                rounded_rect(cr, pill_x, pill_y, text_w + 8.0, 13.0, 4.0);
                cr.clip();
                cr.set_source_rgba(1.0, 1.0, 1.0, 0.98);
                cr.move_to(pill_x + 4.0, pill_y + 10.0);
                let _ = cr.show_text(&label);
                let _ = cr.restore();
            }
        }

        // Current-time / current-slice marker line
        if let Some((marker_col, marker_unit)) = spec.now_marker {
            if marker_col == c_idx {
                let my = grid_top + marker_unit * unit_h;
                cr.set_source_rgba(0.11, 0.37, 0.56, 0.95);
                cr.set_line_width(2.0);
                cr.move_to(x + 2.0, my);
                cr.line_to(x + col_w - 2.0, my);
                let _ = cr.stroke();
                cr.arc(x + 5.0, my, 3.5, 0.0, std::f64::consts::TAU);
                let _ = cr.fill();
            }
        }

        let _ = cr.restore();

        // Crisp column outline
        rounded_rect(cr, x + 0.5, grid_top + 0.5, col_w - 1.0, grid_h - 1.0, radius);
        if col.is_current {
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.95);
            cr.set_line_width(1.6);
        } else {
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.68);
            cr.set_line_width(1.2);
        }
        let _ = cr.stroke();
    }
}

fn rounded_rect(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -FRAC_PI_2, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, FRAC_PI_2);
    cr.arc(x + r, y + h - r, r, FRAC_PI_2, std::f64::consts::PI);
    cr.arc(x + r, y + r, r, std::f64::consts::PI, 3.0 * FRAC_PI_2);
    cr.close_path();
}
