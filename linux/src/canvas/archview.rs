//! Architecture cards (`.arch`): a product-coloured icon tile, the component's role and facts,
//! ports on both sides, format badges on the links and data flowing along them.

use super::draw::{self, set, Font, Rgb, SMALL, SMALL_BOLD};
use super::flowview::{component_color, component_icon};
use super::inspector::{Chip, Inspect, Section};
use super::view::{Model, Reaction};
use crate::widgets::hex;
use claude_deck::canvas::arch::{self, Arch, Edit, Role, BRANDS};
use claude_deck::canvas::store;
use claude_deck::canvas::layout::{self, Dir, LNode, Layout, Opts, Rect};
use gtk::prelude::*;
use gtk::{cairo, gdk, gdk_pixbuf, gio, glib};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Instant;

const W: f64 = 208.0;
const HEAD: f64 = 52.0;
const ROW: f64 = 18.0;
const MAX_ROWS: usize = 4;
const TILE: f64 = 30.0;
const ZONE_TITLE: f64 = 30.0;
/// Particle speed along a link, in diagram units per second.
const SPEED: f64 = 70.0;
const TITLE_FONT: Font = Font { scale: 0.95, bold: true, mono: false };
const VALUE_FONT: Font = Font { scale: 0.78, bold: false, mono: true };

/// Where an editable `.arch` screen lives, so changes made on the canvas can be written back.
pub struct Editor {
    pub path: PathBuf,
    /// Sidecar with the positions of moved cards, by id.
    pub pos: PathBuf,
    /// Session folder: edits go to its events, read by the agent with its next prompt.
    pub dir: PathBuf,
    pub name: String,
    /// Tells the canvas the file changed because of us, not the agent.
    pub saved: Rc<dyn Fn()>,
}

pub struct ArchModel {
    pub arch: Arch,
    text: String,
    editor: Option<Editor>,
    lay: Layout,
    hover: Option<usize>,
    selected: Option<usize>,
    sel_edge: Option<usize>,
    /// Data flowing along the links.
    pub flowing: bool,
    born: Instant,
    /// Cards the user moved, by id (layout positions for the others).
    pos: HashMap<String, (f64, f64)>,
    /// Card being dragged, and whether it moved.
    dragging: Option<(usize, bool)>,
    /// A link being drawn from a card's output port to the pointer.
    connecting: Option<(usize, (f64, f64))>,
}

const PORT_HIT: f64 = 9.0;

/// Colour of a link's format badge.
fn format_color(label: &str) -> Rgb {
    let l = label.to_ascii_lowercase();
    let has = |k: &str| l.split(|c: char| !c.is_alphanumeric()).any(|w| w == k);
    hex(if has("json") {
        0xE8730C
    } else if has("sql") || has("cdc") {
        0x3E7BD6
    } else if has("parquet") || has("avro") || has("orc") || has("delta") || has("iceberg") {
        0x30A46C
    } else if has("csv") || has("xlsx") {
        0x2A9D8F
    } else {
        0x8B8D98
    })
}

/// The leading number of a fact ("45MB/s" → 45).
fn leading_number(v: &str) -> Option<f64> {
    let s: String = v.trim().chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    s.parse().ok()
}

/// Pixel size a logo is rasterised at, then scaled to the tile (sharp up to ~4× zoom).
const LOGO_PX: i32 = 72;

thread_local! {
    static LOGOS: RefCell<HashMap<(usize, bool), Option<gdk_pixbuf::Pixbuf>>> = RefCell::new(HashMap::new());
}

/// A brand's colour, darkened on light backgrounds when it is too pale to read there.
fn brand_color(brand: usize, dark: bool) -> Rgb {
    let c = hex(BRANDS[brand].color);
    if !dark && draw::luminance(c) > 0.6 {
        draw::mix(c, (0.0, 0.0, 0.0), 0.3)
    } else {
        c
    }
}

/// A brand's logo in its colour, rasterised once per theme.
fn logo(brand: usize, dark: bool) -> Option<gdk_pixbuf::Pixbuf> {
    LOGOS.with(|c| {
        c.borrow_mut()
            .entry((brand, dark))
            .or_insert_with(|| {
                let (r, g, b) = brand_color(brand, dark);
                let hexc = format!("#{:02x}{:02x}{:02x}", (r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8);
                let svg = BRANDS[brand].svg?.replacen("<svg ", &format!("<svg fill=\"{hexc}\" "), 1);
                let stream = gio::MemoryInputStream::from_bytes(&glib::Bytes::from_owned(svg.into_bytes()));
                gdk_pixbuf::Pixbuf::from_stream_at_scale(&stream, LOGO_PX, LOGO_PX, true, gio::Cancellable::NONE).ok()
            })
            .clone()
    })
}

fn load_pos(p: &Path) -> HashMap<String, (f64, f64)> {
    let Ok(s) = std::fs::read_to_string(p) else { return HashMap::new() };
    let Ok(serde_json::Value::Object(m)) = serde_json::from_str(&s) else { return HashMap::new() };
    m.into_iter()
        .filter_map(|(k, v)| {
            let a = v.as_array()?;
            Some((k, (a.first()?.as_f64()?, a.get(1)?.as_f64()?)))
        })
        .collect()
}

/// Point at t on the S-curve `draw::s_curve` draws from a to b.
fn curve_at(a: (f64, f64), b: (f64, f64), t: f64) -> (f64, f64) {
    let d = ((b.0 - a.0).abs() * 0.5).max(40.0);
    let (c1, c2) = ((a.0 + d, a.1), (b.0 - d, b.1));
    let u = 1.0 - t;
    (
        u * u * u * a.0 + 3.0 * u * u * t * c1.0 + 3.0 * u * t * t * c2.0 + t * t * t * b.0,
        u * u * u * a.1 + 3.0 * u * u * t * c1.1 + 3.0 * u * t * t * c2.1 + t * t * t * b.1,
    )
}

impl ArchModel {
    pub fn new(text: String, editor: Option<Editor>) -> ArchModel {
        let pos = editor.as_ref().map(|e| load_pos(&e.pos)).unwrap_or_default();
        let mut m = ArchModel {
            arch: arch::parse(&text),
            text,
            editor,
            lay: Layout::default(),
            hover: None,
            selected: None,
            sel_edge: None,
            flowing: true,
            born: Instant::now(),
            pos,
            dragging: None,
            connecting: None,
        };
        m.relayout();
        m
    }

    pub fn editable(&self) -> bool {
        self.editor.is_some()
    }

    /// Apply edits to the file (all or none), tell the agent, and redraw from the new text.
    fn apply(&mut self, edits: Vec<Edit>) -> Reaction {
        let Some(ed) = &self.editor else { return Reaction::None };
        let mut text = self.text.clone();
        for e in &edits {
            match arch::apply(&text, e) {
                Ok(t) => text = t,
                Err(_) => return Reaction::None,
            }
        }
        if std::fs::write(&ed.path, &text).is_err() {
            return Reaction::None;
        }
        (ed.saved)();
        let _ = store::append_event(&ed.dir, &ed.name, edits.iter().map(Edit::describe).collect(), "");
        let sel = self.selected.map(|i| self.arch.nodes[i].id.clone());
        let mut sel = sel;
        for e in &edits {
            if let Edit::Rename(old, new) = e {
                if let Some(p) = self.pos.remove(old) {
                    self.pos.insert(new.clone(), p);
                }
                if sel.as_deref() == Some(old.as_str()) {
                    sel = Some(new.clone());
                }
            }
        }
        self.text = text;
        self.arch = arch::parse(&self.text);
        self.selected = sel.and_then(|id| self.arch.index(&id));
        self.sel_edge = None;
        self.save_pos();
        self.relayout();
        Reaction::Redraw
    }

    fn save_pos(&self) {
        let Some(ed) = &self.editor else { return };
        let ids: HashSet<&str> = self.arch.nodes.iter().map(|n| n.id.as_str()).collect();
        let v: serde_json::Map<String, serde_json::Value> = self
            .pos
            .iter()
            .filter(|(k, _)| ids.contains(k.as_str()))
            .map(|(k, (x, y))| (k.clone(), serde_json::json!([x.round(), y.round()])))
            .collect();
        let _ = std::fs::write(&ed.pos, serde_json::Value::Object(v).to_string());
    }

    /// Forget moved cards and lay everything out again.
    pub fn reset_layout(&mut self) {
        self.pos.clear();
        if let Some(ed) = &self.editor {
            let _ = std::fs::remove_file(&ed.pos);
        }
        self.relayout();
    }

    /// The output port of a card under p.
    fn port_hit(&self, p: (f64, f64)) -> Option<usize> {
        (0..self.arch.nodes.len()).find(|&i| {
            let r = self.rect(i);
            (p.0 - r.right()).abs() <= PORT_HIT && (p.1 - (r.y + HEAD / 2.0)).abs() <= PORT_HIT
        })
    }

    fn edge_hit(&self, p: (f64, f64)) -> Option<usize> {
        let (mut best, mut at) = (7.0, None);
        for (k, e) in self.arch.edges.iter().enumerate() {
            let (a, b) = self.ports(e.from, e.to);
            let d = draw::s_curve_dist(a, b, 1.0, 1.0, p);
            if d < best {
                best = d;
                at = Some(k);
            }
        }
        at
    }

    /// Facts shown on the card (`kind` only steers the icon).
    fn rows(&self, i: usize) -> Vec<&(String, String)> {
        self.arch.nodes[i].facts.iter().filter(|(k, _)| k != "kind").take(MAX_ROWS).collect()
    }

    fn height(&self, i: usize) -> f64 {
        let n = self.rows(i).len();
        if n == 0 {
            HEAD
        } else {
            HEAD + n as f64 * ROW + 10.0
        }
    }

    fn relayout(&mut self) {
        let n = self.arch.nodes.len();
        let mut nodes: Vec<LNode> = (0..n)
            .map(|i| LNode { w: W, h: self.height(i), parent: self.arch.nodes[i].zone.map(|z| n + z), group: false, collapsed: false })
            .collect();
        nodes.extend(self.arch.zones.iter().map(|_| LNode { w: 0.0, h: 0.0, parent: None, group: true, collapsed: false }));
        let edges: Vec<(usize, usize)> = self.arch.edges.iter().map(|e| (e.from, e.to)).collect();
        let label_w = self.arch.edges.iter().map(|e| e.label.chars().count() as f64 * 7.0).fold(0.0, f64::max);
        self.lay = layout::layout(&nodes, &edges, Dir::LR, Opts { node_gap: 28.0, rank_gap: (label_w + 44.0).max(64.0), pad: 18.0, title_h: ZONE_TITLE });
        if self.pos.is_empty() {
            return;
        }
        for i in 0..n {
            if let (Some(&(x, y)), Some(r)) = (self.pos.get(&self.arch.nodes[i].id), self.lay.rects[i].as_mut()) {
                r.x = x;
                r.y = y;
            }
        }
        self.fit_bounds();
    }

    /// Zones around their members and the content size, after cards moved.
    fn fit_bounds(&mut self) {
        let n = self.arch.nodes.len();
        for (z, zone) in self.arch.zones.iter().enumerate() {
            let rs: Vec<Rect> = zone.members.iter().filter_map(|&m| self.lay.rects[m]).collect();
            if rs.is_empty() {
                continue;
            }
            let x0 = rs.iter().map(|r| r.x).fold(f64::MAX, f64::min) - 14.0;
            let y0 = rs.iter().map(|r| r.y).fold(f64::MAX, f64::min) - ZONE_TITLE - 4.0;
            let x1 = rs.iter().map(|r| r.right()).fold(f64::MIN, f64::max) + 14.0;
            let y1 = rs.iter().map(|r| r.bottom()).fold(f64::MIN, f64::max) + 14.0;
            self.lay.rects[n + z] = Some(Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 });
        }
        let all = self.lay.rects.iter().flatten();
        let (w, h) = all.fold((0.0f64, 0.0f64), |(w, h), r| (w.max(r.right()), h.max(r.bottom())));
        self.lay.width = w + 18.0;
        self.lay.height = h + 18.0;
    }

    fn rect(&self, i: usize) -> Rect {
        self.lay.rects.get(i).copied().flatten().unwrap_or_default()
    }

    fn color(&self, i: usize, dark: bool) -> Rgb {
        let n = &self.arch.nodes[i];
        n.brand.map(|b| brand_color(b, dark)).unwrap_or_else(|| component_color(n.kind))
    }

    /// "Kafka · Source": the product (or kind) and where it sits in the flow.
    fn subtitle(&self, i: usize) -> String {
        let n = &self.arch.nodes[i];
        let kind = || {
            let k = n.kind.name();
            match k {
                "node" => String::new(),
                "ui" => "UI".into(),
                _ => format!("{}{}", k[..1].to_uppercase(), &k[1..]),
            }
        };
        // the product, unless the label already names it
        let what = match n.brand() {
            Some(b) if !n.label.to_lowercase().contains(&b.name.to_lowercase()) => b.name.to_string(),
            _ => kind(),
        };
        let role = self.arch.role(i).name();
        if what.is_empty() { role.to_string() } else { format!("{what} · {role}") }
    }

    fn hit(&self, p: (f64, f64)) -> Option<usize> {
        (0..self.arch.nodes.len()).find(|&i| self.rect(i).contains(p.0, p.1))
    }

    fn lit(&self) -> Option<HashSet<usize>> {
        let at = self.selected.or(self.hover)?;
        let (up, down) = self.arch.related(at);
        let mut s: HashSet<usize> = up.into_iter().chain(down).collect();
        s.insert(at);
        Some(s)
    }

    fn ports(&self, from: usize, to: usize) -> ((f64, f64), (f64, f64)) {
        let (a, b) = (self.rect(from), self.rect(to));
        ((a.right(), a.y + HEAD / 2.0), (b.x, b.y + HEAD / 2.0))
    }

    /// How many particles ride a link: more for a faster source.
    fn particles(&self, from: usize) -> usize {
        match self.arch.nodes[from].fact("rate").and_then(leading_number) {
            Some(r) if r > 0.0 => (2.0 + r.log10() * 1.5).clamp(2.0, 7.0) as usize,
            _ => 3,
        }
    }
}

impl Model for ArchModel {
    fn size(&self) -> (f64, f64) {
        (self.lay.width, self.lay.height)
    }

    fn draw(&self, cr: &cairo::Context, w: &gtk::DrawingArea) {
        let t = draw::theme();
        let lit = self.lit();
        let on = |i: usize| lit.as_ref().is_none_or(|s| s.contains(&i));
        let n = self.arch.nodes.len();

        for (z, zone) in self.arch.zones.iter().enumerate() {
            let Some(r) = self.lay.rects.get(n + z).copied().flatten() else { continue };
            set(cr, t.fg, if t.dark { 0.025 } else { 0.03 });
            draw::rounded(cr, r.x, r.y, r.w, r.h, 12.0);
            let _ = cr.fill_preserve();
            set(cr, t.border, 1.0);
            cr.set_line_width(1.0);
            cr.set_dash(&[4.0, 3.0], 0.0);
            let _ = cr.stroke();
            cr.set_dash(&[], 0.0);
            draw::text(cr, w, &zone.name.to_uppercase(), r.x + 12.0, r.y + 8.0, SMALL_BOLD, t.muted, 0.9, 0.0, Some(r.w - 24.0));
        }

        // links, then the data riding them
        cr.set_line_cap(cairo::LineCap::Round);
        let secs = self.born.elapsed().as_secs_f64();
        let mut badges = vec![];
        for (k, e) in self.arch.edges.iter().enumerate() {
            let (p1, p2) = self.ports(e.from, e.to);
            let picked = self.sel_edge == Some(k);
            let hot = picked || lit.as_ref().is_some_and(|s| s.contains(&e.from) && s.contains(&e.to));
            let alpha = if lit.is_some() && !hot { 0.15 } else { 1.0 };
            let c = self.color(e.from, t.dark);
            set(cr, if hot { t.blue } else { t.edge }, alpha * 0.9);
            cr.set_line_width(if picked { 3.0 } else if hot { 2.0 } else { 1.4 });
            draw::s_curve(cr, p1, p2, 1.0, 1.0);
            let _ = cr.stroke();
            draw::arrow_head(cr, p2, (p2.0 - 10.0, p2.1), 7.0);
            if self.flowing {
                let len = ((p2.0 - p1.0).powi(2) + (p2.1 - p1.1).powi(2)).sqrt().max(1.0) * 1.15;
                let np = self.particles(e.from);
                for j in 0..np {
                    let tt = (secs * SPEED / len + j as f64 / np as f64).fract();
                    let (x, y) = curve_at(p1, p2, tt);
                    // fade in and out at the ports
                    let edge_fade = (tt * 8.0).min((1.0 - tt) * 8.0).min(1.0);
                    set(cr, if hot { t.blue } else { c }, alpha * edge_fade);
                    cr.new_sub_path();
                    cr.arc(x, y, 2.6, 0.0, 2.0 * PI);
                    let _ = cr.fill();
                }
            }
            if !e.label.is_empty() {
                badges.push((e.label.clone(), curve_at(p1, p2, 0.5), alpha));
            }
        }
        for (label, mid, alpha) in badges {
            let fc = format_color(&label);
            cr.push_group();
            draw::badge(cr, w, &label, mid.0, mid.1, SMALL_BOLD, fc, t.card, draw::mix(t.card, fc, 0.6));
            let _ = cr.pop_group_to_source();
            let _ = cr.paint_with_alpha(alpha);
        }

        for i in 0..n {
            let r = self.rect(i);
            let nd = &self.arch.nodes[i];
            let kc = self.color(i, t.dark);
            let selected = self.selected == Some(i);
            let target = self.connecting.is_some_and(|(from, p)| from != i && r.contains(p.0, p.1));
            let hot = selected || target || self.hover == Some(i);
            cr.push_group();
            draw::shadow(cr, r.x, r.y, r.w, r.h, 10.0, t.dark);
            set(cr, t.card, 1.0);
            draw::rounded(cr, r.x, r.y, r.w, r.h, 10.0);
            let _ = cr.fill();
            set(cr, if selected || target { t.blue } else if hot { draw::mix(t.border, kc, 0.6) } else { t.border }, 1.0);
            cr.set_line_width(if selected || target { 2.0 } else { 1.0 });
            draw::rounded(cr, r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0, 10.0);
            let _ = cr.stroke();
            // a coloured edge on the left says what product or kind this is
            set(cr, kc, 0.95);
            draw::rounded(cr, r.x + 1.0, r.y + 8.0, 3.0, r.h - 16.0, 1.5);
            let _ = cr.fill();

            let (tx, ty) = (r.x + 13.0, r.y + (HEAD - TILE) / 2.0);
            set(cr, kc, if t.dark { 0.22 } else { 0.14 });
            draw::rounded(cr, tx, ty, TILE, TILE, 7.0);
            let _ = cr.fill();
            match nd.brand.and_then(|b| logo(b, t.dark)) {
                Some(pb) => {
                    let s = 17.0;
                    let _ = cr.save();
                    cr.translate(tx + (TILE - s) / 2.0, ty + (TILE - s) / 2.0);
                    cr.scale(s / LOGO_PX as f64, s / LOGO_PX as f64);
                    cr.set_source_pixbuf(&pb, 0.0, 0.0);
                    let _ = cr.paint();
                    let _ = cr.restore();
                }
                None => {
                    set(cr, kc, 1.0);
                    cr.set_line_width(1.5);
                    component_icon(cr, nd.kind, tx + TILE / 2.0, ty + TILE / 2.0, 14.0);
                    let _ = cr.stroke();
                }
            }

            let text_x = tx + TILE + 10.0;
            let text_w = r.right() - text_x - 12.0;
            draw::text(cr, w, &nd.label, text_x, r.y + 9.0, TITLE_FONT, t.fg, 1.0, 0.0, Some(text_w));
            draw::text(cr, w, &self.subtitle(i), text_x, r.y + 28.0, SMALL, t.muted, 1.0, 0.0, Some(text_w));

            let rows = self.rows(i);
            if !rows.is_empty() {
                set(cr, t.border, 0.8);
                cr.set_line_width(1.0);
                cr.move_to(r.x + 10.0, r.y + HEAD + 0.5);
                cr.line_to(r.right() - 10.0, r.y + HEAD + 0.5);
                let _ = cr.stroke();
                for (k, (key, value)) in rows.iter().enumerate() {
                    let y = r.y + HEAD + 5.0 + k as f64 * ROW;
                    if value.is_empty() {
                        draw::text(cr, w, &format!("● {key}"), r.x + 14.0, y, SMALL, kc, 1.0, 0.0, Some(r.w - 28.0));
                    } else {
                        draw::text(cr, w, key, r.x + 14.0, y, SMALL, t.muted, 1.0, 0.0, Some(80.0));
                        draw::text(cr, w, value, r.right() - 14.0, y + 1.0, VALUE_FONT, t.fg, 1.0, 1.0, Some(r.w - 110.0));
                    }
                }
            }

            // ports where links attach
            let role = self.arch.role(i);
            let edit = self.editable();
            for (px, shown) in [(r.x, matches!(role, Role::Step | Role::Sink)), (r.right(), edit || role != Role::Sink)] {
                if !shown {
                    continue;
                }
                set(cr, t.card, 1.0);
                cr.new_path();
                cr.arc(px, r.y + HEAD / 2.0, 3.5, 0.0, 2.0 * PI);
                let _ = cr.fill_preserve();
                set(cr, kc, 1.0);
                cr.set_line_width(1.5);
                let _ = cr.stroke();
            }
            let _ = cr.pop_group_to_source();
            let _ = cr.paint_with_alpha(if on(i) { 1.0 } else { 0.25 });
        }

        if let Some((from, p)) = self.connecting {
            let r = self.rect(from);
            set(cr, t.blue, 1.0);
            cr.set_line_width(2.0);
            cr.set_dash(&[6.0, 4.0], 0.0);
            draw::s_curve(cr, (r.right(), r.y + HEAD / 2.0), p, 1.0, 1.0);
            let _ = cr.stroke();
            cr.set_dash(&[], 0.0);
            cr.new_sub_path();
            cr.arc(p.0, p.1, 4.0, 0.0, 2.0 * PI);
            let _ = cr.fill();
        }
    }

    fn hover(&mut self, p: Option<(f64, f64)>) -> bool {
        let h = p.and_then(|p| self.hit(p));
        if h != self.hover {
            self.hover = h;
            return true;
        }
        false
    }

    fn tooltip(&self, p: (f64, f64)) -> Option<String> {
        if self.editable() && self.port_hit(p).is_some() {
            return Some("Drag to another component to link them".into());
        }
        let i = self.hit(p)?;
        let how = if self.editable() { "Click to trace its flow · drag to move" } else { "Click to trace its flow" };
        Some(format!("{}\n{}\n{how}", self.arch.nodes[i].label, self.subtitle(i)))
    }

    fn click(&mut self, p: (f64, f64), n: i32, _mods: gdk::ModifierType) -> Reaction {
        if let Some(i) = self.hit(p) {
            self.sel_edge = None;
            if n == 2 && self.editable() {
                self.selected = Some(i);
                return self.act("edit");
            }
            self.selected = if self.selected == Some(i) { None } else { Some(i) };
            return Reaction::Redraw;
        }
        self.selected = None;
        self.sel_edge = self.edge_hit(p).filter(|&k| self.sel_edge != Some(k));
        Reaction::Redraw
    }

    fn grab(&mut self, p: (f64, f64)) -> bool {
        if !self.editable() {
            return false;
        }
        if let Some(i) = self.port_hit(p) {
            self.connecting = Some((i, p));
            return true;
        }
        if let Some(i) = self.hit(p) {
            self.dragging = Some((i, false));
            return true;
        }
        false
    }

    fn drag(&mut self, dx: f64, dy: f64) {
        if let Some((from, p)) = self.connecting {
            self.connecting = Some((from, (p.0 + dx, p.1 + dy)));
            return;
        }
        let Some((i, moved)) = self.dragging else { return };
        if !moved {
            // the first move freezes the layout, so the other cards stay where they are
            for (k, n) in self.arch.nodes.iter().enumerate() {
                let r = self.rect(k);
                self.pos.entry(n.id.clone()).or_insert((r.x, r.y));
            }
            self.dragging = Some((i, true));
        }
        if let Some(r) = self.lay.rects[i].as_mut() {
            r.x = (r.x + dx).max(20.0);
            r.y = (r.y + dy).max(ZONE_TITLE + 10.0);
            self.pos.insert(self.arch.nodes[i].id.clone(), (r.x, r.y));
        }
        self.fit_bounds();
    }

    fn release(&mut self) {
        if let Some((from, p)) = self.connecting.take() {
            if let Some(to) = self.hit(p).filter(|&to| to != from) {
                let (a, b) = (self.arch.nodes[from].id.clone(), self.arch.nodes[to].id.clone());
                self.apply(vec![Edit::AddLink(a, b)]);
            }
            return;
        }
        if let Some((_, true)) = self.dragging.take() {
            self.save_pos();
        }
    }

    fn animating(&self) -> bool {
        self.flowing && !self.arch.edges.is_empty()
    }

    fn inspect(&self) -> Option<Inspect> {
        if let Some(k) = self.sel_edge {
            let e = &self.arch.edges[k];
            let (a, b) = (&self.arch.nodes[e.from], &self.arch.nodes[e.to]);
            let mut actions = vec![];
            if self.editable() {
                actions.push(Chip::new("Edit label", "edit").primary());
                actions.push(Chip::new("Delete link", "delete"));
            }
            actions.push(Chip::new("Clear", "clear"));
            return Some(Inspect {
                kind: "link".into(),
                title: format!("{} → {}", a.label, b.label),
                subtitle: if e.label.is_empty() { "no label".into() } else { e.label.clone() },
                sections: vec![
                    Section::Chips("Ends".into(), vec![Chip::new(a.label.clone(), format!("select:{}", e.from)), Chip::new(b.label.clone(), format!("select:{}", e.to))]),
                    Section::Actions(actions),
                ],
            });
        }
        let i = self.selected?;
        let nd = &self.arch.nodes[i];
        let (up, down) = self.arch.related(i);
        let chips = |v: &[usize]| v.iter().map(|&j| Chip::new(self.arch.nodes[j].label.clone(), format!("select:{j}"))).collect::<Vec<_>>();
        let mut facts: Vec<(String, String)> = vec![("Id".into(), nd.id.clone())];
        if let Some(z) = nd.zone {
            facts.push(("Zone".into(), self.arch.zones[z].name.clone()));
        }
        facts.extend(nd.facts.iter().filter(|(k, _)| k != "kind").map(|(k, v)| (k.clone(), if v.is_empty() { "yes".into() } else { v.clone() })));
        let mut sections = vec![
            Section::Facts(facts),
            Section::Stats(vec![(up.len().to_string(), "upstream".into()), (down.len().to_string(), "downstream".into())]),
        ];
        if !up.is_empty() {
            sections.push(Section::Chips("Comes from".into(), chips(&up)));
        }
        if !down.is_empty() {
            sections.push(Section::Chips("Feeds".into(), chips(&down)));
        }
        let mut actions = vec![Chip::new("Ask Claude", "ask").primary()];
        if self.editable() {
            actions.push(Chip::new("Edit", "edit"));
            actions.push(Chip::new("Delete", "delete"));
        }
        actions.push(Chip::new("Clear", "clear"));
        sections.push(Section::Actions(actions));
        let kind = nd.brand().map(|b| b.name.to_string()).unwrap_or_else(|| nd.kind.name().to_string());
        Some(Inspect { kind, title: nd.label.clone(), subtitle: self.arch.role(i).name().into(), sections })
    }

    fn act(&mut self, action: &str) -> Reaction {
        let (verb, arg) = action.split_once(':').unwrap_or((action, ""));
        let edge = self.sel_edge.map(|k| &self.arch.edges[k]).map(|e| (self.arch.nodes[e.from].id.clone(), self.arch.nodes[e.to].id.clone(), e.label.clone()));
        let node = self.selected.map(|i| self.arch.nodes[i].id.clone());
        match (verb, arg.parse::<usize>().ok()) {
            ("clear", _) => {
                self.selected = None;
                self.sel_edge = None;
                Reaction::Redraw
            }
            ("delete", _) => match (edge, node) {
                (Some((a, b, _)), _) => self.apply(vec![Edit::RemoveLink(a, b)]),
                (None, Some(id)) => self.apply(vec![Edit::Remove(id)]),
                _ => Reaction::None,
            },
            ("edit", _) if self.editable() => match (edge, self.selected) {
                (Some((a, b, label)), _) => Reaction::Input(format!("Label of {a} → {b}"), label, "label:".into()),
                (None, Some(i)) => Reaction::Input("Edit component  ·  id: Label {key: value, …}".into(), arch::decl_line(&self.arch.nodes[i]), "decl:".into()),
                _ => Reaction::None,
            },
            ("label", _) => match edge {
                Some((a, b, _)) => self.apply(vec![Edit::LabelLink(a, b, arg.trim().to_string())]),
                None => Reaction::None,
            },
            // edit the selected component (a new id renames it) or add one
            ("decl" | "new", _) => {
                let line = arg.trim().to_string();
                let parsed = arch::parse(&line);
                let [n] = parsed.nodes.as_slice() else { return Reaction::None };
                if !parsed.edges.is_empty() {
                    return Reaction::None;
                }
                let mut edits = vec![];
                if let (true, Some(old)) = (verb == "decl", node) {
                    if old != n.id {
                        edits.push(Edit::Rename(old, n.id.clone()));
                    }
                } else if self.arch.index(&n.id).is_some() {
                    return Reaction::None;
                }
                let new_id = n.id.clone();
                edits.push(Edit::Declare(line));
                let r = self.apply(edits);
                if verb == "new" {
                    self.selected = self.arch.index(&new_id);
                }
                r
            }
            ("reset", _) => {
                self.reset_layout();
                Reaction::Refit
            }
            ("select", Some(i)) if i < self.arch.nodes.len() => {
                self.sel_edge = None;
                self.selected = Some(i);
                let r = self.rect(i);
                Reaction::Center(r.cx(), r.cy())
            }
            ("flow", _) => {
                self.flowing = !self.flowing;
                Reaction::Redraw
            }
            ("ask", _) => match self.selected {
                Some(i) => Reaction::Ask(format!("About {} ({}) in this architecture: ", self.arch.nodes[i].label, self.arch.nodes[i].id)),
                None => Reaction::None,
            },
            _ => Reaction::None,
        }
    }
}
