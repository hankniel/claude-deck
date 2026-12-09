//! Architecture cards (`.arch`): a product-coloured icon tile, the component's role and facts,
//! ports on both sides, format badges on the links and data flowing along them.

use super::draw::{self, set, Font, Rgb, SMALL, SMALL_BOLD};
use super::flowview::{component_color, component_icon};
use super::inspector::{Chip, Inspect, Section};
use super::view::{Model, Reaction};
use crate::widgets::hex;
use claude_deck::canvas::arch::{Arch, Role, BRANDS};
use claude_deck::canvas::layout::{self, Dir, LNode, Layout, Opts, Rect};
use gtk::prelude::*;
use gtk::{cairo, gdk, gdk_pixbuf, gio, glib};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;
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

pub struct ArchModel {
    pub arch: Arch,
    lay: Layout,
    hover: Option<usize>,
    selected: Option<usize>,
    /// Data flowing along the links.
    pub flowing: bool,
    born: Instant,
}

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
    pub fn new(arch: Arch) -> ArchModel {
        let mut m = ArchModel { arch, lay: Layout::default(), hover: None, selected: None, flowing: true, born: Instant::now() };
        m.relayout();
        m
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
        for e in &self.arch.edges {
            let (p1, p2) = self.ports(e.from, e.to);
            let hot = lit.as_ref().is_some_and(|s| s.contains(&e.from) && s.contains(&e.to));
            let alpha = if lit.is_some() && !hot { 0.15 } else { 1.0 };
            let c = self.color(e.from, t.dark);
            set(cr, if hot { t.blue } else { t.edge }, alpha * 0.9);
            cr.set_line_width(if hot { 2.0 } else { 1.4 });
            draw::s_curve(cr, p1, p2, 1.0, 1.0);
            let _ = cr.stroke();
            draw::arrow_head(cr, p2, (p2.0 - 10.0, p2.1), 7.0);
            if self.flowing {
                let len = ((p2.0 - p1.0).powi(2) + (p2.1 - p1.1).powi(2)).sqrt().max(1.0) * 1.15;
                let k = self.particles(e.from);
                for j in 0..k {
                    let tt = (secs * SPEED / len + j as f64 / k as f64).fract();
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
            let hot = selected || self.hover == Some(i);
            cr.push_group();
            draw::shadow(cr, r.x, r.y, r.w, r.h, 10.0, t.dark);
            set(cr, t.card, 1.0);
            draw::rounded(cr, r.x, r.y, r.w, r.h, 10.0);
            let _ = cr.fill();
            set(cr, if selected { t.blue } else if hot { draw::mix(t.border, kc, 0.6) } else { t.border }, 1.0);
            cr.set_line_width(if selected { 2.0 } else { 1.0 });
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
            for (px, shown) in [(r.x, role != Role::Source), (r.right(), role != Role::Sink)] {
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
        let i = self.hit(p)?;
        Some(format!("{}\n{}\nClick to trace its flow", self.arch.nodes[i].label, self.subtitle(i)))
    }

    fn click(&mut self, p: (f64, f64), _n: i32, _mods: gdk::ModifierType) -> Reaction {
        let h = self.hit(p);
        self.selected = if h == self.selected { None } else { h };
        Reaction::Redraw
    }

    fn animating(&self) -> bool {
        self.flowing && !self.arch.edges.is_empty()
    }

    fn inspect(&self) -> Option<Inspect> {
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
        sections.push(Section::Actions(vec![Chip::new("Ask Claude", "ask").primary(), Chip::new("Clear", "clear")]));
        let kind = nd.brand().map(|b| b.name.to_string()).unwrap_or_else(|| nd.kind.name().to_string());
        Some(Inspect { kind, title: nd.label.clone(), subtitle: self.arch.role(i).name().into(), sections })
    }

    fn act(&mut self, action: &str) -> Reaction {
        let (verb, arg) = action.split_once(':').unwrap_or((action, ""));
        match (verb, arg.parse::<usize>().ok()) {
            ("clear", _) => {
                self.selected = None;
                Reaction::Redraw
            }
            ("select", Some(i)) if i < self.arch.nodes.len() => {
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
