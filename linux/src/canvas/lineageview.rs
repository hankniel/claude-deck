//! Lineage drawn like Databricks Unity Catalog: entity cards with a type icon, namespace and
//! name, expandable column lists, upstream/downstream highlight and column-level lineage.

use super::draw::{self, set, Font, Rgb, BOLD, SMALL, SMALL_BOLD};
use super::inspector::{Chip, Inspect, Section};
use super::view::{Model, Reaction};
use crate::widgets::hex;
use claude_deck::canvas::layout::{self, Dir, LNode, Layout, Opts, Rect};
use claude_deck::canvas::lineage::{self, Lineage};
use gtk::{cairo, gdk};
use std::collections::HashSet;
use std::f64::consts::PI;

const W: f64 = 268.0;
const HEAD: f64 = 58.0;
const ROW: f64 = 26.0;
/// Room above the cards for the lane titles (bronze, silver…).
const LANE_TOP: f64 = 38.0;

pub fn kind_color(kind: &str) -> Rgb {
    hex(match kind {
        "table" => 0x2272B4,
        "view" => 0x7B61FF,
        "mv" => 0x0E8A6D,
        "streaming" => 0xE8730C,
        "notebook" => 0xE0731A,
        "job" => 0xD6455D,
        "pipeline" => 0x0E8A6D,
        "dashboard" => 0xA855C8,
        "query" => 0x1F8FD1,
        "model" => 0xC69100,
        _ => 0x6B7785,
    })
}

pub fn kind_label(kind: &str) -> &'static str {
    match kind {
        "table" => "Table",
        "view" => "View",
        "mv" => "Materialized view",
        "streaming" => "Streaming table",
        "notebook" => "Notebook",
        "job" => "Job",
        "pipeline" => "Pipeline",
        "dashboard" => "Dashboard",
        "query" => "Query",
        "model" => "Model",
        "volume" => "Volume",
        "file" => "File",
        _ => "External",
    }
}

/// A small line icon for an entity type, in a `s`×`s` box at (x, y).
pub fn kind_icon(cr: &cairo::Context, kind: &str, x: f64, y: f64, s: f64, c: Rgb) {
    set(cr, c, 1.0);
    cr.set_line_width(1.5);
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);
    let (l, t, r, b) = (x + s * 0.18, y + s * 0.2, x + s * 0.82, y + s * 0.8);
    match kind {
        "table" | "mv" | "streaming" => {
            draw::rounded(cr, l, t, r - l, b - t, 2.0);
            cr.move_to(l, t + (b - t) / 3.0);
            cr.line_to(r, t + (b - t) / 3.0);
            cr.move_to(l, t + 2.0 * (b - t) / 3.0);
            cr.line_to(r, t + 2.0 * (b - t) / 3.0);
            cr.move_to(l + (r - l) / 2.5, t + (b - t) / 3.0);
            cr.line_to(l + (r - l) / 2.5, b);
            let _ = cr.stroke();
            if kind == "mv" {
                cr.arc(r, t, s * 0.12, 0.0, 2.0 * PI);
                let _ = cr.fill();
            }
            if kind == "streaming" {
                cr.move_to(r - 2.0, t - 3.0);
                cr.line_to(r + 2.0, t);
                cr.line_to(r - 2.0, t + 3.0);
                let _ = cr.stroke();
            }
        }
        "view" => {
            cr.move_to(l, (t + b) / 2.0);
            cr.curve_to(l + 3.0, t, r - 3.0, t, r, (t + b) / 2.0);
            cr.curve_to(r - 3.0, b, l + 3.0, b, l, (t + b) / 2.0);
            let _ = cr.stroke();
            cr.arc((l + r) / 2.0, (t + b) / 2.0, s * 0.1, 0.0, 2.0 * PI);
            let _ = cr.fill();
        }
        "notebook" => {
            draw::rounded(cr, l + 1.0, t - 1.0, r - l - 2.0, b - t + 2.0, 2.0);
            cr.move_to(l + 4.0, t + 3.0);
            cr.line_to(l + 4.0, b - 1.0);
            cr.move_to(l + 7.0, t + 4.0);
            cr.line_to(r - 3.0, t + 4.0);
            cr.move_to(l + 7.0, t + 7.5);
            cr.line_to(r - 4.0, t + 7.5);
            let _ = cr.stroke();
        }
        "job" | "pipeline" => {
            let p = [(l + 1.0, t + 2.0), (r - 1.0, (t + b) / 2.0), (l + 1.0, b - 2.0)];
            cr.move_to(p[0].0, p[0].1);
            cr.line_to(p[1].0, p[1].1);
            cr.line_to(p[2].0, p[2].1);
            let _ = cr.stroke();
            for q in p {
                cr.arc(q.0, q.1, 2.4, 0.0, 2.0 * PI);
                let _ = cr.fill();
            }
        }
        "dashboard" => {
            for (k, hgt) in [0.45, 0.8, 0.6].iter().enumerate() {
                let bx = l + 1.0 + k as f64 * (r - l) / 3.0;
                cr.rectangle(bx, b - (b - t) * hgt, (r - l) / 3.0 - 2.0, (b - t) * hgt);
            }
            let _ = cr.fill();
        }
        "query" => {
            cr.arc(l + (r - l) * 0.42, t + (b - t) * 0.42, s * 0.2, 0.0, 2.0 * PI);
            cr.move_to(l + (r - l) * 0.62, t + (b - t) * 0.62);
            cr.line_to(r, b);
            let _ = cr.stroke();
        }
        "model" => {
            let (cx, cy, k) = ((l + r) / 2.0, (t + b) / 2.0, (r - l) / 2.0);
            cr.move_to(cx, cy - k);
            cr.line_to(cx + k, cy - k / 2.0);
            cr.line_to(cx + k, cy + k / 2.0);
            cr.line_to(cx, cy + k);
            cr.line_to(cx - k, cy + k / 2.0);
            cr.line_to(cx - k, cy - k / 2.0);
            cr.close_path();
            cr.move_to(cx - k, cy - k / 2.0);
            cr.line_to(cx, cy);
            cr.line_to(cx + k, cy - k / 2.0);
            cr.move_to(cx, cy);
            cr.line_to(cx, cy + k);
            let _ = cr.stroke();
        }
        "volume" | "file" => {
            cr.move_to(l + 1.0, t);
            cr.line_to(r - 4.0, t);
            cr.line_to(r, t + 4.0);
            cr.line_to(r, b);
            cr.line_to(l + 1.0, b);
            cr.close_path();
            let _ = cr.stroke();
        }
        _ => {
            // external / source: a database cylinder
            let e = 2.5;
            cr.save().ok();
            cr.translate((l + r) / 2.0, t + e);
            cr.scale((r - l) / 2.0, e);
            cr.arc(0.0, 0.0, 1.0, 0.0, 2.0 * PI);
            cr.restore().ok();
            cr.move_to(l, t + e);
            cr.line_to(l, b - e);
            cr.curve_to(l, b + e / 2.0, r, b + e / 2.0, r, b - e);
            cr.line_to(r, t + e);
            let _ = cr.stroke();
        }
    }
}

pub struct LineageModel {
    pub lin: Lineage,
    expanded: Vec<bool>,
    lay: Layout,
    hover: Option<usize>,
    hover_col: Option<(usize, usize)>,
    sel_col: Option<(usize, usize)>,
    col_lit: HashSet<(usize, usize)>,
    selected: Option<usize>,
    /// Background bands for the layout's columns that share a schema: (band, title).
    lanes: Vec<(Rect, String)>,
    /// Jobs and notebooks drawn as labels on the links they sit on.
    fold: bool,
    /// Links drawn: (from, to, folded steps between them).
    links: Vec<(usize, usize, Vec<usize>)>,
}

enum Hit {
    Header(usize),
    Toggle(usize),
    Column(usize, usize),
}

impl LineageModel {
    pub fn new(lin: Lineage) -> LineageModel {
        let mut expanded = vec![false; lin.nodes.len()];
        if let Some(f) = lin.focus {
            expanded[f] = !lin.nodes[f].columns.is_empty() && lin.nodes[f].columns.len() <= 14;
        }
        let mut m = LineageModel {
            lin,
            expanded,
            lay: Layout::default(),
            hover: None,
            hover_col: None,
            sel_col: None,
            col_lit: HashSet::new(),
            selected: None,
            lanes: vec![],
            fold: true,
            links: vec![],
        };
        m.relayout();
        m
    }

    /// Columns shown on a card: while a column is traced, only the traced ones of the cards it
    /// reaches; otherwise all of them when the card is expanded.
    fn visible(&self, i: usize) -> Vec<usize> {
        if self.sel_col.is_some() {
            let mut v: Vec<usize> = self.col_lit.iter().filter(|(n, _)| *n == i).map(|(_, c)| *c).collect();
            if !v.is_empty() {
                v.sort_unstable();
                return v;
            }
        }
        if self.expanded[i] {
            (0..self.lin.nodes[i].columns.len()).collect()
        } else {
            vec![]
        }
    }

    /// Columns hidden by a trace on a card that shows some.
    fn more(&self, i: usize) -> usize {
        let v = self.visible(i).len();
        if self.sel_col.is_some() && v > 0 {
            self.lin.nodes[i].columns.len() - v
        } else {
            0
        }
    }

    fn height(&self, i: usize) -> f64 {
        let rows = self.visible(i).len();
        if rows == 0 {
            HEAD
        } else {
            HEAD + rows as f64 * ROW + if self.more(i) > 0 { ROW - 4.0 } else { 0.0 } + 8.0
        }
    }

    pub fn relayout(&mut self) {
        let nodes: Vec<LNode> = (0..self.lin.nodes.len())
            .map(|i| LNode { w: W, h: self.height(i), parent: None, group: false, collapsed: false })
            .collect();
        let n = self.lin.nodes.len();
        let (hidden, links) = if self.fold { self.lin.folded() } else { (vec![false; n], self.lin.edges.iter().map(|&(a, b)| (a, b, vec![])).collect()) };
        // lay out the shown nodes only, then map back
        let shown: Vec<usize> = (0..n).filter(|&i| !hidden[i]).collect();
        let at: std::collections::HashMap<usize, usize> = shown.iter().enumerate().map(|(k, &i)| (i, k)).collect();
        let sub: Vec<LNode> = shown.iter().map(|&i| nodes[i].clone()).collect();
        let edges: Vec<(usize, usize)> = links.iter().map(|l| (at[&l.0], at[&l.1])).collect();
        let lay = layout::layout(&sub, &edges, Dir::LR, Opts { node_gap: 26.0, rank_gap: if self.fold { 130.0 } else { 96.0 }, pad: 0.0, title_h: 0.0 });
        let mut rects = vec![None; n];
        for (k, &i) in shown.iter().enumerate() {
            rects[i] = lay.rects[k];
        }
        self.lay = Layout { rects, routes: vec![], width: lay.width, height: lay.height };
        self.links = links;
        self.place_lanes();
    }

    /// Name the layout's columns after the schema their entities share (bronze → silver → gold)
    /// and make room above the cards for the titles. Only when at least two columns have one.
    fn place_lanes(&mut self) {
        self.lanes.clear();
        let mut ranks: Vec<(f64, Vec<usize>)> = vec![];
        for (i, r) in self.lay.rects.iter().enumerate() {
            let Some(r) = r else { continue };
            match ranks.iter_mut().find(|(x, _)| (x - r.x).abs() < 1.0) {
                Some((_, v)) => v.push(i),
                None => ranks.push((r.x, vec![i])),
            }
        }
        let named: Vec<(f64, String)> = ranks
            .iter()
            .filter_map(|(x, ids)| {
                let nodes: Vec<&lineage::Node> = ids.iter().map(|&i| &self.lin.nodes[i]).collect();
                lineage::lane_label(&nodes).map(|l| (*x, l))
            })
            .collect();
        if named.len() < 2 {
            return;
        }
        for r in self.lay.rects.iter_mut().flatten() {
            r.y += LANE_TOP;
        }
        self.lay.height += LANE_TOP;
        for (x, name) in named {
            self.lanes.push((Rect { x: x - 14.0, y: 2.0, w: W + 28.0, h: self.lay.height + 8.0 }, name));
        }
    }

    pub fn set_all_expanded(&mut self, e: bool) {
        for (i, n) in self.lin.nodes.iter().enumerate() {
            self.expanded[i] = e && !n.columns.is_empty();
        }
        self.relayout();
    }

    pub fn focus_center(&self) -> Option<(f64, f64)> {
        self.lin.focus.and_then(|f| self.lay.rects[f]).map(|r| (r.cx(), r.cy()))
    }

    fn rect(&self, i: usize) -> Rect {
        self.lay.rects[i].unwrap_or_default()
    }

    /// Middle of column c's row on card i, if that row is shown.
    fn row_y(&self, i: usize, c: usize) -> Option<f64> {
        let k = self.visible(i).iter().position(|&x| x == c)?;
        Some(self.rect(i).y + HEAD + k as f64 * ROW + ROW / 2.0)
    }

    fn hit(&self, p: (f64, f64)) -> Option<Hit> {
        for i in 0..self.lin.nodes.len() {
            let Some(r) = self.lay.rects[i] else { continue };
            if !r.contains(p.0, p.1) {
                continue;
            }
            if p.1 < r.y + HEAD {
                let has_cols = !self.lin.nodes[i].columns.is_empty();
                return Some(if has_cols && p.0 > r.right() - 40.0 { Hit::Toggle(i) } else { Hit::Header(i) });
            }
            let vis = self.visible(i);
            let k = ((p.1 - r.y - HEAD) / ROW).floor() as usize;
            if let Some(&c) = vis.get(k) {
                return Some(Hit::Column(i, c));
            }
            return Some(Hit::Header(i));
        }
        None
    }

    /// Nodes lit by the hovered / selected entity (itself plus everything up and down).
    fn lit(&self) -> Option<HashSet<usize>> {
        if self.sel_col.is_some() {
            return Some(self.col_lit.iter().map(|(n, _)| *n).collect());
        }
        let at = self.selected.or(self.hover)?;
        let (up, down) = self.lin.related(at);
        let mut s: HashSet<usize> = up.union(&down).copied().collect();
        s.insert(at);
        Some(s)
    }

    fn select_column(&mut self, at: Option<(usize, usize)>) {
        self.sel_col = at;
        self.col_lit = at.map(|a| self.lin.column_related(a)).unwrap_or_default();
        self.relayout();
    }

    fn center_of(&self, i: usize) -> Reaction {
        let r = self.rect(i);
        Reaction::Center(r.cx(), r.cy())
    }
}

impl Model for LineageModel {
    fn size(&self) -> (f64, f64) {
        (self.lay.width, self.lay.height)
    }

    fn draw(&self, cr: &cairo::Context, w: &gtk::DrawingArea) {
        let t = draw::theme();
        let lit = self.lit();
        let on = |i: usize| lit.as_ref().is_none_or(|s| s.contains(&i));
        let blue = t.blue;

        for (band, name) in &self.lanes {
            set(cr, t.fg, if t.dark { 0.025 } else { 0.03 });
            draw::rounded(cr, band.x, band.y, band.w, band.h, 14.0);
            let _ = cr.fill();
            draw::text(cr, w, &name.to_uppercase(), band.x + 14.0, band.y + 10.0, SMALL_BOLD, t.muted, 0.9, 0.0, Some(band.w - 28.0));
        }

        // table-level edges
        cr.set_line_cap(cairo::LineCap::Round);
        let mut badges = vec![];
        for (a, b, via) in &self.links {
            let (a, b) = (*a, *b);
            let (ra, rb) = (self.rect(a), self.rect(b));
            let p1 = (ra.right(), ra.y + HEAD / 2.0);
            let p2 = (rb.x - 1.0, rb.y + HEAD / 2.0);
            let hot = lit.as_ref().is_some_and(|s| s.contains(&a) && s.contains(&b));
            let alpha = if lit.is_some() && !hot { 0.18 } else { 1.0 };
            set(cr, if hot { blue } else { t.edge }, alpha);
            cr.set_line_width(if hot { 2.0 } else { 1.4 });
            draw::s_curve(cr, p1, p2, 1.0, 1.0);
            let _ = cr.stroke();
            draw::arrow_head(cr, p2, (p2.0 - 10.0, p2.1), 8.0);
            if !via.is_empty() {
                let names: Vec<String> = via.iter().map(|&v| self.lin.nodes[v].split_name().1).collect();
                let mut text = names.join(" → ");
                if text.chars().count() > 26 {
                    text = format!("{}…", text.chars().take(25).collect::<String>());
                }
                badges.push((text, ((p1.0 + p2.0) / 2.0, (p1.1 + p2.1) / 2.0), alpha, hot, via[0]));
            }
        }
        for (text, mid, alpha, hot, v) in badges {
            cr.push_group();
            let kc = kind_color(&self.lin.nodes[v].kind);
            draw::badge(cr, w, &format!("⚙ {text}"), mid.0, mid.1, SMALL, if hot { blue } else { kc }, t.card, if hot { blue } else { t.border });
            let _ = cr.pop_group_to_source();
            let _ = cr.paint_with_alpha(alpha);
        }

        // column-level edges
        if self.sel_col.is_some() {
            for e in &self.lin.col_edges {
                if !(self.col_lit.contains(&e.from) && self.col_lit.contains(&e.to)) {
                    continue;
                }
                let (Some(ya), Some(yb)) = (self.row_y(e.from.0, e.from.1), self.row_y(e.to.0, e.to.1)) else { continue };
                if self.lay.rects[e.from.0].is_none() || self.lay.rects[e.to.0].is_none() {
                    continue;
                }
                let (ra, rb) = (self.rect(e.from.0), self.rect(e.to.0));
                let p1 = (ra.right(), ya);
                let p2 = (rb.x - 1.0, yb);
                set(cr, blue, 0.95);
                cr.set_line_width(1.8);
                draw::s_curve(cr, p1, p2, 1.0, 1.0);
                let _ = cr.stroke();
                draw::arrow_head(cr, p2, (p2.0 - 10.0, p2.1), 7.0);
            }
        }

        // cards
        for (i, n) in self.lin.nodes.iter().enumerate() {
            let Some(r) = self.lay.rects[i] else { continue };
            let focus = self.lin.focus == Some(i);
            let alpha = if on(i) {
                1.0
            } else if self.selected.is_some() || self.sel_col.is_some() {
                0.16
            } else {
                0.35
            };
            cr.push_group();
            // shadow
            set(cr, (0.0, 0.0, 0.0), if t.dark { 0.35 } else { 0.07 });
            draw::rounded(cr, r.x, r.y + 2.0, r.w, r.h, 10.0);
            let _ = cr.fill();
            set(cr, t.card, 1.0);
            draw::rounded(cr, r.x, r.y, r.w, r.h, 10.0);
            let _ = cr.fill();
            if focus {
                set(cr, t.blue_tint, 1.0);
                draw::rounded_top(cr, r.x, r.y, r.w, HEAD, 10.0);
                if !self.expanded[i] {
                    draw::rounded(cr, r.x, r.y, r.w, r.h, 10.0);
                }
                let _ = cr.fill();
            }
            let hovered = self.hover == Some(i) || self.selected == Some(i);
            set(cr, if focus || hovered { blue } else { t.border }, 1.0);
            cr.set_line_width(if focus { 2.0 } else if hovered { 1.6 } else { 1.0 });
            draw::rounded(cr, r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0, 10.0);
            let _ = cr.stroke();

            // icon tile
            let kc = kind_color(&n.kind);
            set(cr, kc, if t.dark { 0.22 } else { 0.11 });
            draw::rounded(cr, r.x + 13.0, r.y + 13.0, 32.0, 32.0, 8.0);
            let _ = cr.fill();
            kind_icon(cr, &n.kind, r.x + 13.0, r.y + 13.0, 32.0, kc);

            let (ns, short) = n.split_name();
            let top = if ns.is_empty() { kind_label(&n.kind).to_string() } else { ns };
            let has_cols = !n.columns.is_empty();
            let text_w = r.w - 56.0 - if has_cols { 40.0 } else { 12.0 };
            draw::text(cr, w, &top, r.x + 56.0, r.y + 11.0, SMALL, t.muted, 1.0, 0.0, Some(text_w));
            draw::text(cr, w, &short, r.x + 56.0, r.y + 28.0, BOLD, t.fg, 1.0, 0.0, Some(text_w));
            if has_cols {
                let chev = if self.expanded[i] { "▾" } else { "▸" };
                draw::text(cr, w, &format!("{} {chev}", n.columns.len()), r.right() - 12.0, r.y + 30.0, SMALL, t.muted, 1.0, 1.0, None);
            }
            // rows · freshness, with a status dot
            let st = &n.stats;
            let facts: Vec<&str> = [st.rows.as_str(), st.fresh.as_str()].into_iter().filter(|x| !x.is_empty()).collect();
            if !facts.is_empty() || !st.status.is_empty() {
                let dot = match st.status.as_str() {
                    "late" => crate::widgets::hex(0xF5A524),
                    "failed" => crate::widgets::hex(0xE5484D),
                    _ => crate::widgets::hex(0x3CCF8E),
                };
                let label = if st.rows.is_empty() { facts.join(" · ") } else { format!("{} rows{}", st.rows, if st.fresh.is_empty() { String::new() } else { format!(" · {}", st.fresh) }) };
                let (tw, _) = draw::text(cr, w, &label, r.right() - 12.0, r.y + 9.0, Font { scale: 0.72, ..SMALL }, t.muted, 1.0, 1.0, None);
                set(cr, dot, 1.0);
                cr.new_path();
                cr.arc(r.right() - 18.0 - tw, r.y + 15.5, 3.5, 0.0, 2.0 * PI);
                let _ = cr.fill();
            }

            let vis = self.visible(i);
            if !vis.is_empty() {
                set(cr, t.border, 1.0);
                cr.set_line_width(1.0);
                cr.move_to(r.x, r.y + HEAD + 0.5);
                cr.line_to(r.right(), r.y + HEAD + 0.5);
                let _ = cr.stroke();
                let more = self.more(i);
                if more > 0 {
                    let y = r.y + HEAD + vis.len() as f64 * ROW;
                    draw::text(cr, w, &format!("+ {more} more column{}", if more == 1 { "" } else { "s" }), r.x + 16.0, y + 3.0, SMALL, t.muted, 0.9, 0.0, None);
                }
                for (k, &c) in vis.iter().enumerate() {
                    let col = &n.columns[c];
                    let y = r.y + HEAD + k as f64 * ROW;
                    let sel = self.sel_col == Some((i, c));
                    let lit_c = self.col_lit.contains(&(i, c));
                    let hov = self.hover_col == Some((i, c));
                    if sel || lit_c || hov {
                        set(cr, if sel || lit_c { t.blue_tint } else { t.card_alt }, 1.0);
                        cr.rectangle(r.x + 1.0, y + 1.0, r.w - 2.0, ROW - 1.0);
                        let _ = cr.fill();
                    }
                    let ink = if sel || lit_c { blue } else { t.fg };
                    draw::text(cr, w, &col.name, r.x + 16.0, y + 5.0, SMALL, ink, 1.0, 0.0, Some(r.w * 0.6));
                    if !col.ty.is_empty() {
                        draw::text(cr, w, &col.ty, r.right() - 14.0, y + 5.0, SMALL, t.muted, 1.0, 1.0, Some(r.w * 0.35));
                    }
                }
            }
            let _ = cr.pop_group_to_source();
            let _ = cr.paint_with_alpha(alpha);
        }
    }

    fn hover(&mut self, p: Option<(f64, f64)>) -> bool {
        let (h, hc) = match p.and_then(|p| self.hit(p)) {
            Some(Hit::Header(i)) | Some(Hit::Toggle(i)) => (Some(i), None),
            Some(Hit::Column(i, c)) => (Some(i), Some((i, c))),
            None => (None, None),
        };
        if h != self.hover || hc != self.hover_col {
            self.hover = h;
            self.hover_col = hc;
            return true;
        }
        false
    }

    fn tooltip(&self, p: (f64, f64)) -> Option<String> {
        match self.hit(p)? {
            Hit::Header(i) => {
                let n = &self.lin.nodes[i];
                let (up, down) = self.lin.related(i);
                Some(format!("{}\n{} · {} upstream · {} downstream\nClick to highlight its lineage", n.name, kind_label(&n.kind), up.len(), down.len()))
            }
            Hit::Toggle(i) => Some(if self.expanded[i] { "Hide columns".into() } else { "Show columns".into() }),
            Hit::Column(i, c) => {
                let col = &self.lin.nodes[i].columns[c];
                let n = self.lin.column_related((i, c)).len() - 1;
                Some(format!("{}{}\n{n} related columns — click to trace", col.name, if col.ty.is_empty() { String::new() } else { format!(": {}", col.ty) }))
            }
        }
    }

    fn click(&mut self, p: (f64, f64), _n: i32, _mods: gdk::ModifierType) -> Reaction {
        match self.hit(p) {
            Some(Hit::Toggle(i)) => {
                self.expanded[i] = !self.expanded[i];
                if !self.expanded[i] && self.sel_col.is_some_and(|(n, _)| n == i) {
                    self.select_column(None);
                }
                self.relayout();
            }
            Some(Hit::Header(i)) => {
                self.selected = if self.selected == Some(i) && self.sel_col.is_none() { None } else { Some(i) };
                if self.sel_col.is_some() {
                    self.select_column(None);
                }
            }
            Some(Hit::Column(i, c)) => {
                let at = if self.sel_col == Some((i, c)) { None } else { Some((i, c)) };
                self.select_column(at);
            }
            None => {
                self.selected = None;
                self.select_column(None);
            }
        }
        Reaction::Redraw
    }

    fn act(&mut self, action: &str) -> Reaction {
        let (verb, arg) = action.split_once(':').unwrap_or((action, ""));
        let nums: Vec<usize> = arg.split(':').filter_map(|x| x.parse().ok()).collect();
        let n = self.lin.nodes.len();
        match (verb, nums.as_slice()) {
            ("clear", _) => {
                self.selected = None;
                self.select_column(None);
                Reaction::Redraw
            }
            ("select", [i]) if *i < n => {
                self.select_column(None);
                self.selected = Some(*i);
                self.center_of(*i)
            }
            ("fold", []) => {
                self.fold = !self.fold;
                self.relayout();
                Reaction::Refit
            }
            ("ask", []) => match (self.sel_col, self.selected) {
                (Some((i, c)), _) => Reaction::Ask(format!("About column {}.{}: ", self.lin.nodes[i].name, self.lin.nodes[i].columns[c].name)),
                (None, Some(i)) => Reaction::Ask(format!("About {}: ", self.lin.nodes[i].name)),
                _ => Reaction::None,
            },
            ("col", [i, c]) if *i < n && *c < self.lin.nodes[*i].columns.len() => {
                self.selected = None;
                self.select_column(Some((*i, *c)));
                self.center_of(*i)
            }
            _ => Reaction::None,
        }
    }

    fn inspect(&self) -> Option<Inspect> {
        let name = |i: usize| self.lin.nodes[i].name.clone();
        let col_name = |(i, c): (usize, usize)| format!("{}.{}", self.lin.nodes[i].name, self.lin.nodes[i].columns[c].name);
        let col_chips = |set: HashSet<(usize, usize)>| -> Vec<Chip> {
            let mut v: Vec<(usize, usize)> = set.into_iter().collect();
            v.sort_unstable();
            v.into_iter().map(|a| Chip::new(col_name(a), format!("col:{}:{}", a.0, a.1))).collect()
        };
        if let Some((i, c)) = self.sel_col {
            let col = &self.lin.nodes[i].columns[c];
            let up = self.lin.column_walk((i, c), false);
            let down = self.lin.column_walk((i, c), true);
            let mut sections = vec![];
            if !col.ty.is_empty() {
                sections.push(Section::Facts(vec![("Type".into(), col.ty.clone())]));
            }
            sections.push(Section::Stats(vec![(up.len().to_string(), "columns feed it".into()), (down.len().to_string(), "columns use it".into())]));
            if up.is_empty() {
                sections.push(Section::Note("A source column: nothing upstream feeds it.".into()));
            } else {
                sections.push(Section::Chips("Comes from".into(), col_chips(up)));
            }
            if !down.is_empty() {
                sections.push(Section::Chips("Feeds".into(), col_chips(down)));
            }
            sections.push(Section::Actions(vec![
                Chip::new("Ask Claude", "ask"),
                Chip::new("Stop tracing", "clear"),
                Chip::new(self.lin.nodes[i].split_name().1, format!("select:{i}")),
            ]));
            return Some(Inspect { kind: "column".into(), title: col.name.clone(), subtitle: name(i), sections });
        }
        let i = self.selected?;
        let nd = &self.lin.nodes[i];
        let (up, down) = self.lin.related(i);
        let consumers = down.iter().filter(|&&d| !self.lin.nodes[d].is_data()).count();
        let node_chips = |set: &HashSet<usize>| -> Vec<Chip> {
            let mut v: Vec<usize> = set.iter().copied().collect();
            v.sort_unstable();
            v.into_iter().map(|j| Chip::new(name(j), format!("select:{j}"))).collect()
        };
        let st = &nd.stats;
        let mut facts = vec![];
        for (k, v) in [("Rows", &st.rows), ("Updated", &st.fresh), ("Owner", &st.owner), ("Status", &st.status)] {
            if !v.is_empty() {
                facts.push((k.to_string(), v.clone()));
            }
        }
        let mut sections = vec![];
        if st.status == "late" || st.status == "failed" {
            sections.push(Section::Warn(format!("This entity is {}: everything downstream may be stale.", st.status)));
        }
        if !facts.is_empty() {
            sections.push(Section::Facts(facts));
        }
        sections.push(Section::Stats(vec![
            (up.len().to_string(), "upstream".into()),
            ((down.len() - consumers).to_string(), "downstream data".into()),
            (consumers.to_string(), "jobs & consumers".into()),
        ]));
        if !down.is_empty() {
            sections.push(Section::Note(format!("Changing it can affect {} entit{} downstream.", down.len(), if down.len() == 1 { "y" } else { "ies" })));
        }
        if !up.is_empty() {
            sections.push(Section::Chips("Upstream".into(), node_chips(&up)));
        }
        if !down.is_empty() {
            sections.push(Section::Chips("Downstream".into(), node_chips(&down)));
        }
        if !nd.columns.is_empty() {
            let chips = nd
                .columns
                .iter()
                .enumerate()
                .map(|(c, col)| Chip::new(if col.ty.is_empty() { col.name.clone() } else { format!("{} {}", col.name, col.ty) }, format!("col:{i}:{c}")))
                .collect();
            sections.push(Section::Chips(format!("Columns ({}) · click to trace", nd.columns.len()), chips));
        }
        sections.push(Section::Actions(vec![Chip::new("Ask Claude about this", "ask")]));
        let (ns, short) = nd.split_name();
        Some(Inspect { kind: kind_label(&nd.kind).into(), title: short, subtitle: ns, sections })
    }
}
