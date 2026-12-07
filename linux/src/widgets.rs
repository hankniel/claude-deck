//! Theme colours and small drawn widgets (usage rings, bars, badges).

use gtk::prelude::*;
use gtk::{cairo, gdk};
use std::f64::consts::PI;

pub type Rgb = (f64, f64, f64);

pub const fn hex(h: u32) -> Rgb {
    (((h >> 16) & 0xff) as f64 / 255.0, ((h >> 8) & 0xff) as f64 / 255.0, (h & 0xff) as f64 / 255.0)
}

pub const ACCENT: Rgb = hex(0xCC6B4A);
pub const RED: Rgb = hex(0xE5484D);
pub const ORANGE: Rgb = hex(0xF0902E);

/// Validated categorical palette (light, dark). Series colour follows the entity's position.
const SERIES: [(u32, u32); 8] = [
    (0x2A78D6, 0x3987E5),
    (0xEB6834, 0xD95926),
    (0x1BAF7A, 0x199E70),
    (0xEDA100, 0xC98500),
    (0xE87BA4, 0xD55181),
    (0x008300, 0x008300),
    (0x6250D6, 0x9085E9),
    (0xE34948, 0xE66767),
];

pub fn is_dark() -> bool {
    adw::StyleManager::default().is_dark()
}

pub fn series(i: usize) -> Rgb {
    let (l, d) = SERIES[i % SERIES.len()];
    hex(if is_dark() { d } else { l })
}

pub fn other_series() -> Rgb {
    hex(if is_dark() { 0x6E6C67 } else { 0x9A9893 })
}

/// Colour of an account in charts: fixed by its position in the account list.
pub fn account_color(name: &str, accounts: &[String]) -> Rgb {
    match accounts.iter().position(|a| a == name) {
        Some(i) => series(i),
        None => other_series(),
    }
}

pub fn usage_color(pct: f64, line: f64) -> Rgb {
    if pct >= line {
        RED
    } else if pct >= line * 0.75 {
        ORANGE
    } else {
        ACCENT
    }
}

pub fn fg(w: &impl IsA<gtk::Widget>) -> Rgb {
    let c: gdk::RGBA = w.as_ref().color();
    (c.red() as f64, c.green() as f64, c.blue() as f64)
}

pub fn set(cr: &cairo::Context, c: Rgb, a: f64) {
    cr.set_source_rgba(c.0, c.1, c.2, a);
}

pub fn rounded_rect(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -PI / 2.0, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, PI / 2.0);
    cr.arc(x + r, y + h - r, r, PI / 2.0, PI);
    cr.arc(x + r, y + r, r, PI, 1.5 * PI);
    cr.close_path();
}

/// Concentric rings: outer = 5-hour window, inner = 7-day window.
pub fn rings(five: Option<f64>, week: Option<f64>, threshold: f64, weekly: f64, size: i32, line: f64) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_content_width(size);
    area.set_content_height(size);
    area.set_valign(gtk::Align::Center);
    area.set_draw_func(move |a, cr, w, h| {
        let c = (w.min(h) as f64) / 2.0;
        let (cx, cy) = (w as f64 / 2.0, h as f64 / 2.0);
        let muted = fg(a);
        for (i, (pct, limit)) in [(five, threshold), (week, weekly)].into_iter().enumerate() {
            let r = c - line / 2.0 - i as f64 * (line + 1.5);
            if r <= 0.0 {
                continue;
            }
            let color = match pct {
                Some(p) => usage_color(p, limit),
                None => muted,
            };
            cr.set_line_width(line);
            set(cr, color, if pct.is_some() { 0.18 } else { 0.12 });
            cr.arc(cx, cy, r, 0.0, 2.0 * PI);
            let _ = cr.stroke();
            let p = (pct.unwrap_or(0.0).clamp(0.0, 100.0)) / 100.0;
            if p > 0.0 {
                set(cr, color, 1.0);
                cr.set_line_cap(cairo::LineCap::Round);
                cr.arc(cx, cy, r, -PI / 2.0, -PI / 2.0 + 2.0 * PI * p);
                let _ = cr.stroke();
            }
        }
    });
    area
}

/// A thin horizontal progress bar.
pub fn thin_bar(pct: f64, color: Rgb, height: i32) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_content_height(height);
    area.set_hexpand(true);
    area.set_valign(gtk::Align::Center);
    area.set_draw_func(move |a, cr, w, h| {
        let (w, h) = (w as f64, h as f64);
        set(cr, fg(a), 0.10);
        rounded_rect(cr, 0.0, 0.0, w, h, h / 2.0);
        let _ = cr.fill();
        let fw = (w * pct.clamp(0.0, 100.0) / 100.0).max(h);
        set(cr, color, 1.0);
        rounded_rect(cr, 0.0, 0.0, fw, h, h / 2.0);
        let _ = cr.fill();
    });
    area
}

pub fn dot(color: Rgb, size: i32) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_content_width(size);
    area.set_content_height(size);
    area.set_valign(gtk::Align::Center);
    area.set_draw_func(move |_, cr, w, h| {
        set(cr, color, 1.0);
        cr.arc(w as f64 / 2.0, h as f64 / 2.0, w.min(h) as f64 / 2.0, 0.0, 2.0 * PI);
        let _ = cr.fill();
    });
    area
}

pub fn label(text: &str, classes: &[&str]) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.set_xalign(0.0);
    for c in classes {
        l.add_css_class(c);
    }
    l
}

pub fn badge(text: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.add_css_class("plan-badge");
    l.set_valign(gtk::Align::Center);
    l
}

pub const CSS: &str = r#"
@define-color accent_bg_color #cc6b4a;
@define-color accent_color #b8573a;
@define-color accent_fg_color #ffffff;

.plan-badge {
  font-size: 0.72em;
  font-weight: 600;
  padding: 0 6px;
  border-radius: 999px;
  background-color: alpha(currentColor, 0.10);
  color: alpha(currentColor, 0.75);
}
.folder-default { font-size: 0.75em; font-weight: 600; color: @accent_color; }
.sidebar-section {
  font-size: 0.8em;
  font-weight: 700;
  opacity: 0.55;
  margin: 14px 14px 4px 14px;
}
.deck-card { padding: 18px; border-radius: 16px; }
.kpi-value { font-size: 24pt; font-weight: 600; font-feature-settings: "tnum"; }
.numeric { font-feature-settings: "tnum"; }
.dash-title { font-size: 1.45em; font-weight: 800; }
.over { color: #e5484d; }
.picker-row { padding: 10px 12px; }
.claude-icon { color: @accent_color; }
.event-icon { border-radius: 999px; min-width: 24px; min-height: 24px; background-color: alpha(@accent_bg_color, 0.14); color: @accent_color; }
.event-icon.limit { background-color: alpha(#f0902e, 0.16); color: #d0731a; }
vte-terminal { padding: 8px 4px 4px 14px; }
.nav-badge { font-size: 0.75em; font-weight: 700; padding: 0 7px; border-radius: 999px; background-color: @accent_bg_color; color: @accent_fg_color; }
.osd-tools { background-color: alpha(@window_bg_color, 0.92); border-radius: 8px; box-shadow: 0 1px 4px alpha(black, 0.18); }
.osd-tools button { min-height: 28px; min-width: 30px; }
.osd-title { padding: 5px 10px; border-radius: 8px; background-color: alpha(@window_bg_color, 0.92); box-shadow: 0 1px 4px alpha(black, 0.14); }
.minimap { border-radius: 10px; }
.board-stat { padding: 10px 14px; border-radius: 12px; border: 1px solid alpha(currentColor, 0.1); background-color: alpha(currentColor, 0.03); }
.board-stat.good .board-stat-n { color: @success_color; }
.board-stat.warn { border-color: alpha(@warning_color, 0.5); background-color: alpha(@warning_color, 0.08); }
.board-stat.warn .board-stat-n { color: @warning_color; }
.board-stat-n { font-size: 22px; font-weight: 700; }
.board-stat-cap { font-size: 12px; opacity: 0.65; }
.board-h { font-size: 11px; font-weight: 700; letter-spacing: 1px; opacity: 0.7; margin-top: 4px; }
.board-h.warning { opacity: 1; }
.board-sub { font-size: 12px; opacity: 0.6; margin-top: 6px; }
.board-side { padding: 12px; border-radius: 14px; background-color: alpha(currentColor, 0.025); border: 1px solid alpha(currentColor, 0.08); }
.board-pct { font-size: 12px; opacity: 0.7; }
.deck-card { border-radius: 14px; padding: 14px 16px; }
.needs-card { border-radius: 10px; border: 1px solid alpha(@warning_color, 0.45); background-color: alpha(@warning_color, 0.07); }
.task-row { padding: 2px 4px; border-radius: 8px; }
.task-row.row-doing { background-color: alpha(@accent_color, 0.07); }
button.task-pill.task-state { min-height: 22px; padding: 0 9px; border-radius: 999px; font-size: 11.5px; font-weight: 600; min-width: 78px; }
.task-pill.task-todo { background-color: alpha(currentColor, 0.06); }
.task-pill.task-doing { background-color: alpha(@accent_color, 0.18); color: @accent_color; }
.task-pill.task-done { background-color: alpha(@success_color, 0.16); color: @success_color; }
.task-pill.task-blocked { background-color: alpha(@error_color, 0.16); color: @error_color; }
.insp-scroll { background-color: @window_bg_color; box-shadow: inset 1px 0 alpha(currentColor, 0.12); }
.insp { padding: 12px 14px 18px 14px; }
.insp-kind { font-size: 10px; font-weight: 700; letter-spacing: 1px; padding: 1px 6px; border-radius: 5px; border: 1px solid alpha(currentColor, 0.2); opacity: 0.75; }
.insp-close { min-height: 22px; min-width: 22px; padding: 0; }
.insp-title { font-family: monospace; font-weight: 700; font-size: 15px; margin-top: 2px; }
.insp-sub { font-size: 12px; opacity: 0.65; }
.insp-h { font-size: 10px; font-weight: 700; letter-spacing: 1px; opacity: 0.6; margin-top: 10px; }
.insp-note { font-size: 12.5px; opacity: 0.8; }
.insp-warn { font-size: 12.5px; padding: 7px 10px; border-radius: 8px; background-color: alpha(@warning_color, 0.14); border: 1px solid alpha(@warning_color, 0.4); }
.insp-facts { margin-top: 6px; font-size: 12.5px; }
.insp-key { opacity: 0.6; }
.insp-stat { padding: 6px 9px; border-radius: 9px; border: 1px solid alpha(currentColor, 0.12); background-color: alpha(currentColor, 0.03); }
.insp-stat-n { font-size: 18px; font-weight: 700; }
.insp-stat-cap { font-size: 11px; opacity: 0.6; }
.insp-chip { font-family: monospace; font-size: 11.5px; min-height: 22px; padding: 1px 9px; border-radius: 999px; background-color: alpha(currentColor, 0.05); border: 1px solid alpha(currentColor, 0.14); box-shadow: none; }
.insp-chip:hover { border-color: @accent_color; }
.insp-chip.inert { opacity: 0.8; }
.insp-code { font-family: monospace; font-size: 12px; padding: 8px 10px; border-radius: 8px; background-color: alpha(currentColor, 0.05); border: 1px solid alpha(currentColor, 0.12); }
.insp-btn { min-height: 26px; padding: 2px 10px; }
.insp-src { margin-top: 8px; border-radius: 10px; border: 1px solid alpha(currentColor, 0.12); background-color: alpha(currentColor, 0.035); }
.insp-src-head { padding: 2px 4px 2px 4px; border-bottom: 1px solid alpha(currentColor, 0.08); }
.insp-src-link { padding: 2px 6px; min-height: 24px; }
.insp-src-link:hover .insp-src-title { color: @accent_color; }
.insp-src-title { font-family: "JetBrains Mono", monospace; font-size: 11px; opacity: 0.8; }
.insp-src-btn { min-height: 24px; min-width: 24px; padding: 0; }
.insp-src-more { font-size: 11.5px; min-height: 26px; border-top: 1px solid alpha(currentColor, 0.08); border-radius: 0 0 10px 10px; }
.insp-links { margin-top: 2px; }
.insp-link { padding: 4px 8px; min-height: 26px; border-radius: 7px; }
button.insp-link:hover { background-color: alpha(@accent_color, 0.10); }
button.insp-link:hover .insp-link-title { color: @accent_color; }
.insp-link-glyph { font-family: "JetBrains Mono", monospace; font-size: 11px; font-weight: 700; min-width: 18px; padding: 0 2px; border-radius: 5px; background-color: alpha(@accent_color, 0.13); color: @accent_color; }
.insp-link-title { font-family: "JetBrains Mono", monospace; font-size: 12px; font-weight: 600; }
.insp-link-sub { font-size: 11px; opacity: 0.5; }
.insp-badge { font-size: 9px; font-weight: 800; letter-spacing: 0.5px; padding: 0 5px; border-radius: 4px; }
.badge-new { background-color: alpha(#3fb96f, 0.18); color: #3fb96f; }
.badge-changed { background-color: alpha(#f0a03c, 0.18); color: #e0902c; }
.insp-ai { margin-top: 8px; padding: 10px 12px; border-radius: 10px; background-image: linear-gradient(135deg, alpha(@accent_color, 0.13), alpha(#b48cff, 0.08)); border: 1px solid alpha(@accent_color, 0.25); }
.insp-ai-h { font-size: 9.5px; font-weight: 800; letter-spacing: 1px; color: @accent_color; }
.insp-ai-text { font-size: 12.5px; line-height: 1.4; }
.insp-chip.inert { opacity: 0.85; font-family: inherit; font-size: 12px; border-radius: 8px; border: none; border-left: 3px solid alpha(@accent_color, 0.6); background-color: alpha(currentColor, 0.04); padding: 6px 10px; }
textview.code-view { font-family: "JetBrains Mono", monospace; font-size: 10.5pt; font-feature-settings: "calt" 0, "liga" 0; background-color: transparent; }
textview.code-view text { background-color: transparent; }
textview.code-view text selection { background-color: alpha(@accent_color, 0.32); }
textview.code-view.compact { font-size: 11.5px; }
.code-gutter { font-family: "JetBrains Mono", monospace; font-size: 10pt; box-shadow: inset -1px 0 alpha(currentColor, 0.07); }
.code-gutter.compact { font-size: 11px; }
.code-bar { padding: 4px 8px 4px 16px; min-height: 36px; border-bottom: 1px solid alpha(currentColor, 0.08); }
.code-bar button { min-height: 28px; min-width: 28px; padding: 0 4px; }
.code-name { font-weight: 700; font-size: 13px; }
.code-lang { font-size: 10.5px; font-weight: 700; padding: 1px 8px; border-radius: 999px; background-color: alpha(@accent_color, 0.14); color: @accent_color; }
.code-info { font-size: 11.5px; opacity: 0.55; }
.code-live { font-size: 11px; font-weight: 700; color: #3fb96f; }
.code-find { padding: 6px 10px 6px 16px; border-bottom: 1px solid alpha(currentColor, 0.08); background-color: alpha(currentColor, 0.025); }
.code-syms list { background: none; }
.code-sym-list row { padding: 4px 8px; border-radius: 6px; }
.code-sym-list row:hover { background-color: alpha(@accent_color, 0.12); }
.code-sym-kind { font-family: "JetBrains Mono", monospace; font-weight: 700; font-size: 11px; min-width: 16px; color: @accent_color; }
.code-sym-name { font-family: "JetBrains Mono", monospace; font-size: 12px; }
.code-sym-line { font-size: 11px; opacity: 0.5; }
.sev { font-size: 0.75em; font-weight: 700; padding: 1px 8px; border-radius: 999px; min-width: 52px; }
.sev-high { background-color: alpha(#e5484d, 0.16); color: #d13a3f; }
.sev-medium { background-color: alpha(#f0902e, 0.18); color: #c26a10; }
.sev-low, .sev-note { background-color: alpha(currentColor, 0.10); }
.code-block { padding: 10px 12px; border-radius: 8px; background-color: alpha(currentColor, 0.06); font-size: 0.92em; }
.doc-list, .doc-list row { background: none; }
.doc-list row.commented { box-shadow: inset 3px 0 @accent_bg_color; }
.task-state { min-width: 26px; padding: 0 4px; font-size: 1.15em; }
.task-doing { color: @accent_color; }
.task-done { color: #30a46c; }
.task-blocked { color: #e5484d; }
.session-chip { padding: 6px 10px; }
.status-pill { font-size: 0.75em; font-weight: 700; padding: 1px 8px; border-radius: 999px; }
.cat-todo { background-color: alpha(currentColor, 0.10); }
.cat-doing { background-color: alpha(#4c9ae8, 0.18); color: #3b82d0; }
.cat-done { background-color: alpha(#30a46c, 0.18); color: #2b8f5f; }
.type-badge { font-size: 0.72em; font-weight: 800; min-width: 18px; min-height: 18px; border-radius: 4px; color: white; background-color: #6b7785; }
.type-story { background-color: #30a46c; } .type-bug { background-color: #e5484d; } .type-task { background-color: #4c9ae8; }
.type-epic { background-color: #8e4ec6; } .type-subtask, .type-subtask { background-color: #7a8ca3; }
.avatar-initials { font-size: 0.7em; font-weight: 700; min-width: 22px; min-height: 22px; border-radius: 999px; background-color: alpha(@accent_bg_color, 0.22); }
.jira-column { padding: 10px; border-radius: 12px; background-color: alpha(currentColor, 0.04); }
.jira-column.drop-hover { background-color: alpha(@accent_bg_color, 0.14); }
.jira-card { padding: 10px 12px; }
.jira-card.selected-card { box-shadow: inset 0 0 0 2px @accent_bg_color; }
.blocked-flag { font-size: 0.72em; font-weight: 700; color: #e5484d; }
.epic-chip { font-size: 0.72em; font-weight: 600; padding: 0 6px; border-radius: 4px; background-color: alpha(#8e4ec6, 0.16); color: #8e4ec6; }
.comment { padding: 8px 10px; border-radius: 8px; background-color: alpha(currentColor, 0.05); }
.git-letter { font-weight: 800; font-family: monospace; min-width: 14px; }
.git-modified { color: #d0a215; } .git-added, .git-untracked { color: #30a46c; } .git-deleted { color: #e5484d; } .git-renamed { color: #4c9ae8; }
"#;
