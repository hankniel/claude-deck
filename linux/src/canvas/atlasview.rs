//! Code Atlas: the code base as a map you zoom into — modules → files → functions — built from
//! the code (`claude_deck::atlas`), with what the Claude session wrote painted on it, an
//! inspector to read each piece, an "I understand this" mark, and a reading tour.

use super::draw::{self, set, Font, BOLD, MONO, SMALL, SMALL_BOLD};
use super::inspector::{self, Chip, Inspect, Link, Section};
use super::view::{Model, Reaction};
use claude_deck::atlas::{self, Index, Provenance, SymKind};
use claude_deck::canvas::layout::{self, Dir, LNode, Opts, Rect};
use claude_deck::canvas::store::Activity;
use gtk::{cairo, gdk};
use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;
use std::path::PathBuf;
use std::time::Instant;

const W: f64 = 250.0;
const H: f64 = 62.0;
const SYM_W: f64 = 460.0;
const SYM_H: f64 = 60.0;
const GHOST_W: f64 = 220.0;
const BUSY_MS: f64 = 9000.0;

#[derive(Clone, Debug, PartialEq)]
enum Level {
    System,
    Module(String),
    File(usize),
}

#[derive(Clone, Debug, PartialEq)]
enum Ref {
    Module(String),
    File(usize),
    Symbol(usize),
}

struct Card {
    rect: Rect,
    what: Ref,
    /// A neighbour shown for context (another module / file), not part of this level.
    ghost: bool,
}

pub struct AtlasModel {
    idx: Index,
    prov: Provenance,
    /// Session folder (provenance, "understood" marks); None for a plain folder.
    session: Option<PathBuf>,
    understood: HashSet<String>,
    level: Level,
    cards: Vec<Card>,
    /// (from card, to card, calls)
    edges: Vec<(usize, usize, usize)>,
    width: f64,
    height: f64,
    hover: Option<usize>,
    selected: Option<Ref>,
    /// Reading tour over the session's changes: (symbols in reading order, position).
    tour: Option<(Vec<usize>, usize)>,
    busy: HashMap<String, (Instant, bool)>,
    /// Haiku explanations asked for in this view: symbol key → answer or error.
    explained: std::rc::Rc<std::cell::RefCell<HashMap<String, Result<String, String>>>>,
    asking: std::rc::Rc<std::cell::RefCell<HashSet<String>>>,
    /// Refresh the side panel (an explanation arrived).
    on_done: Option<std::rc::Rc<dyn Fn()>>,
}

/// A colour per prompt of the session.
fn turn_color(n: u32) -> draw::Rgb {
    let p = [0x5AA9FF, 0xB48CFF, 0x2FD3C5, 0xFFB547, 0xFF6B7A, 0x7EE2B8, 0xF08BD0, 0xC9D86B];
    crate::widgets::hex(p[(n as usize).wrapping_sub(1) % p.len()])
}

fn short(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

impl AtlasModel {
    pub fn new(root: PathBuf, session: Option<PathBuf>) -> AtlasModel {
        let idx = atlas::build(&root);
        let prov = session.as_ref().map(|s| Provenance::load(s, &root)).unwrap_or_default();
        let understood = session
            .as_ref()
            .and_then(|s| std::fs::read_to_string(s.join("atlas-understood.json")).ok())
            .and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok())
            .unwrap_or_default()
            .into_iter()
            .collect();
        let mut m = AtlasModel {
            idx,
            prov,
            session,
            understood,
            level: Level::System,
            cards: vec![],
            edges: vec![],
            width: 0.0,
            height: 0.0,
            hover: None,
            selected: None,
            tour: None,
            busy: HashMap::new(),
            explained: Default::default(),
            asking: Default::default(),
            on_done: None,
        };
        m.relayout();
        m
    }

    pub fn set_on_done(&mut self, f: std::rc::Rc<dyn Fn()>) {
        self.on_done = Some(f);
    }

    pub fn title(&self) -> String {
        let root = self.idx.root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        match &self.level {
            Level::System => root,
            Level::Module(m) => format!("{root} › {m}"),
            Level::File(f) => format!("{root} › {}", self.idx.files[*f].path),
        }
    }

    fn sym_key(&self, s: usize) -> String {
        let sy = &self.idx.symbols[s];
        format!("{}::{}", self.idx.files[sy.file].path, sy.name)
    }

    fn sym_status(&self, s: usize) -> Option<&'static str> {
        let sy = &self.idx.symbols[s];
        self.prov.status(&self.idx.files[sy.file].path, sy.line, sy.end)
    }

    fn file_status(&self, f: usize) -> Option<&'static str> {
        let p = &self.idx.files[f].path;
        if self.prov.whole.contains(p) {
            return Some("added");
        }
        self.prov.lines.get(p).filter(|m| !m.is_empty()).map(|_| "changed")
    }

    fn changed_symbols(&self) -> Vec<usize> {
        (0..self.idx.symbols.len()).filter(|&s| self.idx.symbols[s].kind != SymKind::Type && self.sym_status(s).is_some()).collect()
    }

    fn changed_in(&self, files: &[usize]) -> usize {
        files.iter().flat_map(|&f| self.idx.symbols_in(f)).filter(|&s| self.sym_status(s).is_some()).count()
    }

    fn save_understood(&self) {
        if let Some(s) = &self.session {
            let mut v: Vec<&String> = self.understood.iter().collect();
            v.sort();
            let _ = std::fs::write(s.join("atlas-understood.json"), serde_json::to_string(&v).unwrap_or_default());
        }
    }

    fn relayout(&mut self) {
        self.cards.clear();
        self.edges.clear();
        self.hover = None;
        match self.level.clone() {
            Level::System => {
                let mods = self.idx.modules();
                let pos: HashMap<String, usize> = mods.iter().enumerate().map(|(i, m)| (m.clone(), i)).collect();
                let e = self.idx.group_edges(|s| self.idx.files[self.idx.symbols[s].file].module.clone());
                let edges: Vec<(usize, usize)> = e.iter().map(|((a, b), _)| (pos[a], pos[b])).collect();
                let nodes: Vec<LNode> = mods.iter().map(|_| LNode { w: W, h: H, parent: None, group: false, collapsed: false }).collect();
                let l = layout::layout(&nodes, &edges, Dir::LR, Opts { node_gap: 28.0, rank_gap: 110.0, pad: 0.0, title_h: 0.0 });
                for (i, m) in mods.iter().enumerate() {
                    self.cards.push(Card { rect: l.rects[i].unwrap_or_default(), what: Ref::Module(m.clone()), ghost: false });
                }
                self.edges = e.iter().map(|((a, b), n)| (pos[a], pos[b], *n)).collect();
                self.width = l.width;
                self.height = l.height;
            }
            Level::Module(m) => {
                let files = self.idx.files_in(&m);
                let fpos: HashMap<usize, usize> = files.iter().enumerate().map(|(i, &f)| (f, i)).collect();
                // neighbours: other modules calling in / called
                let modkey = |s: usize| self.idx.files[self.idx.symbols[s].file].module.clone();
                let mut ghosts: Vec<String> = vec![];
                let mut raw: HashMap<(String, String), usize> = HashMap::new();
                for &(a, b) in &self.idx.calls {
                    let (fa, fb) = (self.idx.symbols[a].file, self.idx.symbols[b].file);
                    let ka = if fpos.contains_key(&fa) { format!("f{fa}") } else { format!("m{}", modkey(a)) };
                    let kb = if fpos.contains_key(&fb) { format!("f{fb}") } else { format!("m{}", modkey(b)) };
                    if ka == kb || (ka.starts_with('m') && kb.starts_with('m')) {
                        continue;
                    }
                    for k in [&ka, &kb] {
                        if let Some(g) = k.strip_prefix('m') {
                            if !ghosts.iter().any(|x| x == g) {
                                ghosts.push(g.to_string());
                            }
                        }
                    }
                    *raw.entry((ka, kb)).or_default() += 1;
                }
                ghosts.sort();
                let index_of = |k: &str| -> usize {
                    match k.split_at(1) {
                        ("f", f) => fpos[&f.parse::<usize>().unwrap()],
                        (_, g) => files.len() + ghosts.iter().position(|x| x == g).unwrap(),
                    }
                };
                let mut nodes: Vec<LNode> = files.iter().map(|_| LNode { w: W, h: H, parent: None, group: false, collapsed: false }).collect();
                nodes.extend(ghosts.iter().map(|_| LNode { w: GHOST_W, h: 46.0, parent: None, group: false, collapsed: false }));
                let mut e: Vec<((usize, usize), usize)> = raw.iter().map(|((a, b), n)| ((index_of(a), index_of(b)), *n)).collect();
                e.sort();
                let edges: Vec<(usize, usize)> = e.iter().map(|x| x.0).collect();
                let l = layout::layout(&nodes, &edges, Dir::LR, Opts { node_gap: 22.0, rank_gap: 100.0, pad: 0.0, title_h: 0.0 });
                for (i, &f) in files.iter().enumerate() {
                    self.cards.push(Card { rect: l.rects[i].unwrap_or_default(), what: Ref::File(f), ghost: false });
                }
                for (k, g) in ghosts.iter().enumerate() {
                    self.cards.push(Card { rect: l.rects[files.len() + k].unwrap_or_default(), what: Ref::Module(g.clone()), ghost: true });
                }
                self.edges = e.into_iter().map(|((a, b), n)| (a, b, n)).collect();
                self.width = l.width;
                self.height = l.height;
            }
            Level::File(f) => {
                // the file's symbols in a column, callers on the left, callees on the right
                let syms = self.idx.symbols_in(f);
                let set: HashSet<usize> = syms.iter().copied().collect();
                let mut callers: Vec<usize> = vec![];
                let mut callees: Vec<usize> = vec![];
                for &(a, b) in &self.idx.calls {
                    if set.contains(&b) && !set.contains(&a) && !callers.contains(&a) {
                        callers.push(a);
                    }
                    if set.contains(&a) && !set.contains(&b) && !callees.contains(&b) {
                        callees.push(b);
                    }
                }
                callers.truncate(14);
                callees.truncate(14);
                let x_mid = GHOST_W + 120.0;
                let x_right = x_mid + SYM_W + 120.0;
                let mut pos: HashMap<usize, usize> = HashMap::new();
                for (i, &s) in syms.iter().enumerate() {
                    pos.insert(s, self.cards.len());
                    self.cards.push(Card { rect: Rect { x: x_mid, y: i as f64 * (SYM_H + 14.0), w: SYM_W, h: SYM_H }, what: Ref::Symbol(s), ghost: false });
                }
                let col_h = syms.len() as f64 * (SYM_H + 14.0);
                for (side, list, x) in [(0, &callers, 0.0), (1, &callees, x_right)] {
                    let off = ((col_h - list.len() as f64 * 56.0) / 2.0).max(0.0);
                    for (i, &s) in list.iter().enumerate() {
                        let k = self.cards.len();
                        self.cards.push(Card { rect: Rect { x, y: off + i as f64 * 56.0, w: GHOST_W, h: 44.0 }, what: Ref::Symbol(s), ghost: true });
                        let _ = side;
                        pos.entry(s).or_insert(k);
                    }
                }
                for &(a, b) in &self.idx.calls {
                    let (Some(&ca), Some(&cb)) = (pos.get(&a), pos.get(&b)) else { continue };
                    let inner = set.contains(&a) && set.contains(&b);
                    if ca != cb && !inner {
                        self.edges.push((ca, cb, 1));
                    }
                }
                self.width = x_right + GHOST_W;
                self.height = col_h.max(callers.len().max(callees.len()) as f64 * 56.0);
            }
        }
    }

    fn card_at(&self, p: (f64, f64)) -> Option<usize> {
        self.cards.iter().rposition(|c| c.rect.contains(p.0, p.1))
    }

    fn card_of(&self, r: &Ref) -> Option<usize> {
        self.cards.iter().position(|c| !c.ghost && &c.what == r).or_else(|| self.cards.iter().position(|c| &c.what == r))
    }

    fn go(&mut self, level: Level) -> Reaction {
        self.level = level;
        self.relayout();
        Reaction::Refit
    }

    /// Open the file a symbol lives in and select it.
    fn reveal_symbol(&mut self, s: usize) -> Reaction {
        let f = self.idx.symbols[s].file;
        let refit = self.level != Level::File(f);
        if refit {
            self.level = Level::File(f);
            self.relayout();
        }
        self.selected = Some(Ref::Symbol(s));
        match self.card_of(&Ref::Symbol(s)) {
            Some(c) if !refit => Reaction::Center(self.cards[c].rect.cx(), self.cards[c].rect.cy()),
            _ => Reaction::Refit,
        }
    }

    fn up(&mut self) -> Reaction {
        match self.level.clone() {
            Level::System => Reaction::None,
            Level::Module(_) => self.go(Level::System),
            Level::File(f) => {
                let m = self.idx.files[f].module.clone();
                self.selected = Some(Ref::File(f));
                self.go(Level::Module(m))
            }
        }
    }

    fn files_of(&self, r: &Ref) -> Vec<usize> {
        match r {
            Ref::Module(m) => self.idx.files_in(m),
            Ref::File(f) => vec![*f],
            Ref::Symbol(s) => vec![self.idx.symbols[*s].file],
        }
    }

    fn busy_on(&self, r: &Ref) -> Option<(f64, bool)> {
        let files = self.files_of(r);
        let mut best: Option<(f64, bool)> = None;
        for f in files {
            if let Some((at, w)) = self.busy.get(&self.idx.files[f].path) {
                let el = at.elapsed().as_secs_f64() * 1000.0;
                if el < BUSY_MS && best.is_none_or(|b| el / BUSY_MS < b.0) {
                    best = Some((el / BUSY_MS, *w));
                }
            }
        }
        best
    }

    fn snippet(&self, s: usize, max: usize) -> String {
        let sy = &self.idx.symbols[s];
        let path = self.idx.root.join(&self.idx.files[sy.file].path);
        let text = std::fs::read_to_string(path).unwrap_or_default();
        let lines: Vec<&str> = text.lines().skip(sy.line as usize - 1).take(((sy.end - sy.line + 1) as usize).min(max)).collect();
        let indent = lines.iter().filter(|l| !l.trim().is_empty()).map(|l| l.len() - l.trim_start().len()).min().unwrap_or(0);
        let mut out: Vec<String> = lines.iter().map(|l| l.get(indent..).unwrap_or(l.trim_start()).to_string()).collect();
        if (sy.end - sy.line + 1) as usize > max {
            out.push(format!("… {} more lines", (sy.end - sy.line + 1) as usize - max));
        }
        out.join("\n")
    }

    /// The symbol's lines as shown in a code card: text, first line number, lines left out.
    fn code_card(&self, s: usize, max: usize) -> Section {
        let sy = &self.idx.symbols[s];
        let fl = &self.idx.files[sy.file];
        let text = std::fs::read_to_string(self.idx.root.join(&fl.path)).unwrap_or_default();
        let total = (sy.end - sy.line + 1) as usize;
        let lines: Vec<&str> = text.lines().skip(sy.line as usize - 1).take(total.min(max)).collect();
        let indent = lines.iter().filter(|l| !l.trim().is_empty()).map(|l| l.len() - l.trim_start().len()).min().unwrap_or(0);
        let body: Vec<&str> = lines.iter().map(|l| l.get(indent..).unwrap_or(l.trim_start())).collect();
        let ext = fl.path.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
        Section::Code(inspector::Code {
            heading: format!("{}:{}", short(&fl.path), sy.line),
            text: body.join("\n"),
            ext,
            first: sy.line,
            open: format!("open:{s}"),
            more: total.saturating_sub(max) as u32,
        })
    }

    fn sym_link(&self, s: usize) -> Link {
        let sy = &self.idx.symbols[s];
        let glyph = match sy.kind {
            SymKind::Function => "ƒ",
            SymKind::Type => "T",
            SymKind::Model => "▦",
        };
        let l = Link::new(glyph, &sy.name, short(&self.idx.files[sy.file].path), format!("sym:{s}"));
        match self.sym_status(s) {
            Some("added") => l.badge("NEW"),
            Some(_) => l.badge("CHANGED"),
            None => l,
        }
    }

    fn sym_subtitle(&self, s: usize) -> String {
        let sy = &self.idx.symbols[s];
        let who = match self.sym_status(s) {
            Some("added") => " · written by Claude",
            Some(_) => " · changed by Claude",
            None => "",
        };
        format!("{} · lines {}–{}{who}", self.idx.files[sy.file].path, sy.line, sy.end)
    }

    fn overview(&self) -> Inspect {
        let changed = self.changed_symbols();
        let got = changed.iter().filter(|&&s| self.understood.contains(&self.sym_key(s))).count();
        let mut sections = vec![Section::Stats(vec![
            (self.idx.files.len().to_string(), "files".into()),
            (self.idx.symbols.len().to_string(), "functions & types".into()),
            (self.idx.calls.len().to_string(), "calls".into()),
        ])];
        if self.session.is_some() {
            let files: HashSet<usize> = changed.iter().map(|&s| self.idx.symbols[s].file).collect();
            sections.push(Section::Stats(vec![
                (files.len().to_string(), "files changed".into()),
                (changed.len().to_string(), "functions changed".into()),
                (format!("{got}/{}", changed.len()), "you understand".into()),
            ]));
            if changed.is_empty() {
                sections.push(Section::Note("Nothing written in this session yet. What Claude edits from now on is painted here.".into()));
            } else {
                let unread: Vec<Link> = self
                    .idx
                    .reading_order(&changed)
                    .into_iter()
                    .filter(|s| !self.understood.contains(&self.sym_key(*s)))
                    .map(|s| self.sym_link(s))
                    .collect();
                if !unread.is_empty() {
                    sections.push(Section::Actions(vec![Chip::new("▶ Start the reading tour", "tour").primary()]));
                    sections.push(Section::Links(format!("Not read yet ({}) · in reading order", unread.len()), unread));
                }
            }
            if !self.prov.turns.is_empty() {
                let chips = self.prov.turns.iter().rev().take(8).map(|t| Chip::new(format!("#{}  {}", t.n, t.prompt), "")).collect();
                sections.push(Section::Chips("Prompts this session".into(), chips));
            }
        }
        if self.idx.truncated {
            sections.push(Section::Warn("Large repository: only the first 4000 files are mapped.".into()));
        }
        sections.push(Section::Note("Double-click to zoom in, Esc to go back up. Edges are calls found in the code by name.".into()));
        Inspect { kind: "code atlas".into(), title: self.title(), subtitle: String::new(), sections }
    }

    fn inspect_symbol(&self, s: usize, tour: Option<(usize, usize)>) -> Inspect {
        let sy = &self.idx.symbols[s];
        let path = &self.idx.files[sy.file].path;
        let mut sections = vec![];
        if let Some((i, n)) = tour {
            sections.push(Section::Note(format!(
                "Step {} of {n}. Read what it calls before what calls it; mark it understood to move on.",
                i + 1
            )));
        }
        // a plain-words explanation: cached, or asked for on request
        let key = self.sym_key(s);
        let code = self.snippet(s, 200);
        let known = self.explained.borrow().get(&key).cloned().or_else(|| atlas::cached_summary(path, &code).map(Ok));
        match known {
            Some(Ok(t)) => sections.push(Section::Explain(t)),
            Some(Err(e)) => sections.push(Section::Warn(format!("Couldn't explain it: {e}"))),
            None if self.asking.borrow().contains(&key) => sections.push(Section::Explain("Asking Claude Haiku…".into())),
            None => sections.push(Section::Actions(vec![Chip::new("✦ Explain in plain words", format!("explain:{s}"))])),
        }
        sections.push(self.code_card(s, 24));
        let got = self.understood.contains(&self.sym_key(s));
        let mut acts = vec![];
        if tour.is_some() {
            acts.push(Chip::new("✓ Got it, next →", "tour:next").primary());
            acts.push(Chip::new("← Back", "tour:prev"));
        } else if self.session.is_some() {
            let c = Chip::new(if got { "✓ Understood · undo" } else { "✓ I understand this" }, format!("got:{s}"));
            acts.push(if got { c } else { c.primary() });
        }
        acts.push(Chip::new("Open code", format!("open:{s}")));
        acts.push(Chip::new("Ask Claude", format!("ask:{s}")));
        sections.push(Section::Actions(acts));
        let turns = self.prov.turns_in(path, sy.line, sy.end);
        if !turns.is_empty() {
            let chips = turns
                .iter()
                .map(|(t, n)| Chip::new(format!("#{t} · {n} lines · {}", self.prov.prompt(*t).unwrap_or("")), ""))
                .collect();
            sections.push(Section::Chips("Why it is here · the prompts that wrote it".into(), chips));
        }
        let callers = self.idx.callers(s);
        if !callers.is_empty() {
            sections.push(Section::Links(format!("Called by ({})", callers.len()), callers.iter().map(|&c| self.sym_link(c)).collect()));
        }
        let callees = self.idx.callees(s);
        if !callees.is_empty() {
            sections.push(Section::Links(format!("Calls ({})", callees.len()), callees.iter().map(|&c| self.sym_link(c)).collect()));
        }
        if tour.is_some() {
            sections.push(Section::Actions(vec![Chip::new("Stop the tour", "tour:stop")]));
        }
        let kind = match sy.kind {
            SymKind::Function => "function",
            SymKind::Type => "type",
            SymKind::Model => "model",
        };
        Inspect { kind: if tour.is_some() { "reading tour".into() } else { kind.into() }, title: sy.name.clone(), subtitle: self.sym_subtitle(s), sections }
    }
}

impl Model for AtlasModel {
    fn size(&self) -> (f64, f64) {
        (self.width.max(10.0), self.height.max(10.0))
    }

    fn animating(&self) -> bool {
        self.busy.values().any(|(at, _)| at.elapsed().as_secs_f64() * 1000.0 < BUSY_MS)
    }

    fn draw(&self, cr: &cairo::Context, w: &gtk::DrawingArea) {
        let t = draw::theme();
        let sel_card = self.selected.as_ref().and_then(|r| self.card_of(r));
        // focus: the selection and what it is linked to
        let lit: Option<HashSet<usize>> = sel_card.map(|c| {
            let mut s: HashSet<usize> = self.edges.iter().filter(|e| e.0 == c || e.1 == c).flat_map(|e| [e.0, e.1]).collect();
            s.insert(c);
            s
        });
        let on = |c: usize| lit.as_ref().is_none_or(|s| s.contains(&c));

        cr.set_line_cap(cairo::LineCap::Round);
        for &(a, b, n) in &self.edges {
            let (ra, rb) = (self.cards[a].rect, self.cards[b].rect);
            let hot = sel_card.is_some_and(|c| c == a || c == b) || self.hover.is_some_and(|h| h == a || h == b);
            let (p1, p2) = if rb.x >= ra.right() - 10.0 {
                ((ra.right(), ra.cy()), (rb.x, rb.cy()))
            } else if ra.x >= rb.right() - 10.0 {
                ((ra.x, ra.cy()), (rb.right(), rb.cy()))
            } else {
                ((ra.right(), ra.cy()), (rb.right(), rb.cy()))
            };
            let alpha = if lit.is_some() && !hot { 0.12 } else { 0.9 };
            set(cr, if hot { t.accent } else { t.edge }, alpha);
            cr.set_line_width(if hot { 2.0 } else { (1.0 + (n as f64).ln() * 0.5).min(3.0) });
            draw::port_curve(cr, p1, p2, true);
            let _ = cr.stroke();
            draw::arrow_head(cr, p2, (p2.0 + if p2.0 > p1.0 { -10.0 } else { 10.0 }, p2.1), 6.0);
            if n > 1 && (hot || lit.is_none()) && !matches!(self.level, Level::File(_)) {
                cr.push_group();
                draw::badge(cr, w, &format!("{n} calls"), (p1.0 + p2.0) / 2.0, (p1.1 + p2.1) / 2.0, Font { scale: 0.72, ..SMALL }, t.muted, t.card, t.border);
                let _ = cr.pop_group_to_source();
                let _ = cr.paint_with_alpha(alpha);
            }
        }

        for (k, c) in self.cards.iter().enumerate() {
            let r = c.rect;
            let (title, sub, status, files): (String, String, Option<&str>, Vec<usize>) = match &c.what {
                Ref::Module(m) => {
                    let files = self.idx.files_in(m);
                    let syms: usize = files.iter().map(|&f| self.idx.symbols_in(f).len()).sum();
                    let ch = self.changed_in(&files);
                    let st = if ch > 0 { Some("changed") } else { None };
                    (m.clone(), format!("{} files · {syms} symbols{}", files.len(), if ch > 0 { format!(" · {ch} changed") } else { String::new() }), st, files)
                }
                Ref::File(f) => {
                    let fl = &self.idx.files[*f];
                    let n = self.idx.symbols_in(*f).len();
                    (short(&fl.path).to_string(), format!("{n} symbols · {} lines", fl.lines), self.file_status(*f), vec![*f])
                }
                Ref::Symbol(s) => {
                    let sy = &self.idx.symbols[*s];
                    let sub = if c.ghost { short(&self.idx.files[sy.file].path).to_string() } else { sy.sig.clone() };
                    (sy.name.clone(), sub, self.sym_status(*s), vec![sy.file])
                }
            };
            let _ = files;
            let alpha = if on(k) { if c.ghost { 0.7 } else { 1.0 } } else { 0.16 };
            cr.push_group();
            draw::shadow(cr, r.x, r.y, r.w, r.h, 10.0, t.dark);
            set(cr, t.card, 1.0);
            draw::rounded(cr, r.x, r.y, r.w, r.h, 10.0);
            let _ = cr.fill();
            let status_c = match status {
                Some("added") => crate::widgets::hex(0x3CCF8E),
                Some(_) => crate::widgets::hex(0xF5A524),
                None => t.border,
            };
            let picked = sel_card == Some(k);
            set(cr, if picked { t.accent } else if self.hover == Some(k) { t.blue } else { status_c }, 1.0);
            cr.set_line_width(if picked { 2.4 } else if status.is_some() { 1.6 } else { 1.0 });
            if c.ghost {
                cr.set_dash(&[5.0, 4.0], 0.0);
            }
            draw::rounded(cr, r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0, 10.0);
            let _ = cr.stroke();
            cr.set_dash(&[], 0.0);
            // provenance strip: one band per prompt that wrote it
            if let Ref::Symbol(s) = &c.what {
                let sy = &self.idx.symbols[*s];
                let turns = self.prov.turns_in(&self.idx.files[sy.file].path, sy.line, sy.end);
                let total: usize = turns.iter().map(|x| x.1).sum::<usize>().max(1);
                let mut y = r.y + 8.0;
                for (tn, n) in &turns {
                    let hgt = (r.h - 16.0) * *n as f64 / total as f64;
                    set(cr, turn_color(*tn), 0.95);
                    cr.rectangle(r.x + 1.5, y, 3.5, hgt);
                    let _ = cr.fill();
                    y += hgt;
                }
            }
            // icon tile
            let (tc, glyph) = match &c.what {
                Ref::Module(_) => (crate::widgets::hex(0x5B8DEF), "▦"),
                Ref::File(_) => (crate::widgets::hex(0x2A9D8F), "▤"),
                Ref::Symbol(s) => match self.idx.symbols[*s].kind {
                    SymKind::Function => (crate::widgets::hex(0xD97757), "ƒ"),
                    SymKind::Type => (crate::widgets::hex(0x8E6CC9), "T"),
                    SymKind::Model => (crate::widgets::hex(0x3E8ED0), "⛁"),
                },
            };
            let tile = if c.ghost { 26.0 } else { 34.0 };
            let (tx, ty) = (r.x + 12.0, r.cy() - tile / 2.0);
            set(cr, tc, if t.dark { 0.22 } else { 0.12 });
            draw::rounded(cr, tx, ty, tile, tile, 8.0);
            let _ = cr.fill();
            draw::text(cr, w, glyph, tx + tile / 2.0, ty + tile / 2.0 - 9.0, BOLD, tc, 1.0, 0.5, None);
            let x = tx + tile + 10.0;
            let maxw = r.right() - x - 14.0 - if status.is_some() { 50.0 } else { 0.0 };
            let font_t = if c.ghost { SMALL_BOLD } else { BOLD };
            draw::text(cr, w, &title, x, r.cy() - if c.ghost { 15.0 } else { 18.0 }, font_t, t.fg, 1.0, 0.0, Some(maxw));
            draw::text(cr, w, &sub, x, r.cy() + 1.0, if matches!(c.what, Ref::Symbol(_)) && !c.ghost { MONO } else { SMALL }, t.muted, 1.0, 0.0, Some(r.right() - x - 14.0));
            if let Some(st) = status {
                draw::badge(cr, w, if st == "added" { "NEW" } else { "CHANGED" }, r.right() - 34.0, r.y + 2.0, Font { scale: 0.66, ..SMALL_BOLD }, (0.05, 0.05, 0.07), status_c, status_c);
            }
            if let Ref::Symbol(s) = &c.what {
                if self.understood.contains(&self.sym_key(*s)) {
                    set(cr, crate::widgets::hex(0x3CCF8E), 1.0);
                    cr.arc(r.right() - 12.0, r.bottom() - 12.0, 7.0, 0.0, 2.0 * PI);
                    let _ = cr.fill();
                    draw::text(cr, w, "✓", r.right() - 12.0, r.bottom() - 20.0, Font { scale: 0.7, ..SMALL_BOLD }, (0.05, 0.05, 0.07), 1.0, 0.5, None);
                }
            }
            if let Some((frac, writes)) = self.busy_on(&c.what) {
                let el = at_pulse();
                set(cr, if writes { t.accent } else { t.blue }, (1.0 - frac) * (0.55 + 0.45 * (el * 5.0).sin().abs()));
                cr.set_line_width(3.0);
                draw::rounded(cr, r.x - 4.0, r.y - 4.0, r.w + 8.0, r.h + 8.0, 13.0);
                let _ = cr.stroke();
            }
            let _ = cr.pop_group_to_source();
            let _ = cr.paint_with_alpha(alpha);
        }
    }

    fn hover(&mut self, p: Option<(f64, f64)>) -> bool {
        let h = p.and_then(|p| self.card_at(p));
        if h != self.hover {
            self.hover = h;
            return true;
        }
        false
    }

    fn tooltip(&self, p: (f64, f64)) -> Option<String> {
        let c = &self.cards[self.card_at(p)?];
        Some(match &c.what {
            Ref::Module(m) => format!("{m}\nDouble-click to open the module"),
            Ref::File(f) => format!("{}\nDouble-click to see its functions", self.idx.files[*f].path),
            Ref::Symbol(s) => format!("{}\n{}:{}", self.idx.symbols[*s].sig, self.idx.files[self.idx.symbols[*s].file].path, self.idx.symbols[*s].line),
        })
    }

    fn click(&mut self, p: (f64, f64), n: i32, _mods: gdk::ModifierType) -> Reaction {
        let Some(k) = self.card_at(p) else {
            self.selected = None;
            return Reaction::Redraw;
        };
        let what = self.cards[k].what.clone();
        let ghost = self.cards[k].ghost;
        self.tour = None;
        if n >= 2 || ghost {
            return match what {
                Ref::Module(m) => self.go(Level::Module(m)),
                Ref::File(f) => self.go(Level::File(f)),
                Ref::Symbol(s) if ghost => self.reveal_symbol(s),
                Ref::Symbol(s) => self.act(&format!("open:{s}")),
            };
        }
        self.selected = if self.selected.as_ref() == Some(&what) { None } else { Some(what) };
        Reaction::Redraw
    }

    fn act(&mut self, action: &str) -> Reaction {
        let (verb, arg) = action.split_once(':').unwrap_or((action, ""));
        let sym = arg.parse::<usize>().ok().filter(|&s| s < self.idx.symbols.len()).or_else(|| self.idx.symbols.iter().position(|s| s.name == arg));
        match (verb, sym) {
            ("clear", _) => {
                if self.tour.is_some() {
                    self.tour = None;
                    return Reaction::Redraw;
                }
                if self.selected.take().is_some() {
                    return Reaction::Redraw;
                }
                self.up()
            }
            ("up", _) => self.up(),
            ("module", _) => self.go(Level::Module(arg.to_string())),
            ("file", _) => match arg.parse::<usize>().ok().filter(|&f| f < self.idx.files.len()) {
                Some(f) => self.go(Level::File(f)),
                None => Reaction::None,
            },
            ("sym", Some(s)) => {
                self.tour = None;
                self.reveal_symbol(s)
            }
            ("open", Some(s)) => {
                let sy = &self.idx.symbols[s];
                Reaction::Open(self.idx.root.join(&self.idx.files[sy.file].path).to_string_lossy().to_string(), Some(sy.line))
            }
            ("ask", Some(s)) => {
                let sy = &self.idx.symbols[s];
                Reaction::Ask(format!("About {} ({}:{}): ", sy.name, self.idx.files[sy.file].path, sy.line))
            }
            ("explain", Some(s)) => {
                let key = self.sym_key(s);
                if self.asking.borrow().contains(&key) {
                    return Reaction::None;
                }
                let sy = &self.idx.symbols[s];
                let (path, name, code) = (self.idx.files[sy.file].path.clone(), sy.name.clone(), self.snippet(s, 200));
                let context = self.idx.context(s);
                self.asking.borrow_mut().insert(key.clone());
                let (res, asking, done) = (self.explained.clone(), self.asking.clone(), self.on_done.clone());
                let job = gtk::gio::spawn_blocking(move || atlas::summarize(&path, &name, &code, &context).map_err(|e| format!("{e:#}")));
                gtk::glib::spawn_future_local(async move {
                    let r = job.await.unwrap_or_else(|_| Err("the request stopped".into()));
                    asking.borrow_mut().remove(&key);
                    res.borrow_mut().insert(key, r);
                    if let Some(f) = done {
                        f();
                    }
                });
                Reaction::Redraw
            }
            ("got", Some(s)) => {
                let key = self.sym_key(s);
                if !self.understood.remove(&key) {
                    self.understood.insert(key);
                }
                self.save_understood();
                Reaction::Redraw
            }
            ("tour", _) => match arg {
                "" => {
                    let order: Vec<usize> =
                        self.idx.reading_order(&self.changed_symbols()).into_iter().filter(|s| !self.understood.contains(&self.sym_key(*s))).collect();
                    let Some(&first) = order.first() else { return Reaction::None };
                    self.tour = Some((order, 0));
                    let r = self.reveal_symbol(first);
                    self.tour = self.tour.take().or(None);
                    r
                }
                "next" | "prev" => {
                    let Some((order, i)) = self.tour.clone() else { return Reaction::None };
                    if arg == "next" {
                        let key = self.sym_key(order[i]);
                        self.understood.insert(key);
                        self.save_understood();
                    }
                    let j = if arg == "next" { i + 1 } else { i.saturating_sub(1) };
                    if j >= order.len() {
                        self.tour = None;
                        self.selected = None;
                        return self.go(Level::System);
                    }
                    let r = self.reveal_symbol(order[j]);
                    self.tour = Some((order, j));
                    r
                }
                _ => {
                    self.tour = None;
                    Reaction::Redraw
                }
            },
            _ => Reaction::None,
        }
    }

    fn inspect(&self) -> Option<Inspect> {
        if let Some((order, i)) = &self.tour {
            return Some(self.inspect_symbol(order[*i], Some((*i, order.len()))));
        }
        let Some(sel) = &self.selected else { return Some(self.overview()) };
        Some(match sel {
            Ref::Symbol(s) => self.inspect_symbol(*s, None),
            Ref::File(f) => {
                let fl = &self.idx.files[*f];
                let syms = self.idx.symbols_in(*f);
                let links = syms
                    .iter()
                    .map(|&s| {
                        let mut l = self.sym_link(s);
                        l.sub = format!("line {}", self.idx.symbols[s].line);
                        l
                    })
                    .collect();
                let mut sections = vec![Section::Stats(vec![
                    (fl.lines.to_string(), "lines".into()),
                    (syms.len().to_string(), "symbols".into()),
                    (syms.iter().filter(|&&s| self.sym_status(s).is_some()).count().to_string(), "changed".into()),
                ])];
                sections.push(Section::Actions(vec![Chip::new("Show its functions", format!("file:{f}")).primary()]));
                sections.push(Section::Links(format!("Defines ({})", syms.len()), links));
                Inspect { kind: "file".into(), title: short(&fl.path).to_string(), subtitle: format!("{} · module {}", fl.path, fl.module), sections }
            }
            Ref::Module(m) => {
                let files = self.idx.files_in(m);
                let links = files
                    .iter()
                    .map(|&f| {
                        let n = self.idx.symbols_in(f).len();
                        Link::new("≡", short(&self.idx.files[f].path), format!("{n} symbols"), format!("file:{f}"))
                    })
                    .collect();
                let mk = |s: usize| self.idx.files[self.idx.symbols[s].file].module.clone();
                let edges = self.idx.group_edges(mk);
                let ins: Vec<Link> = edges.iter().filter(|((_, b), _)| b == m).map(|((a, _), n)| Link::new("▣", a, format!("{n} calls"), format!("module:{a}"))).collect();
                let outs: Vec<Link> = edges.iter().filter(|((a, _), _)| a == m).map(|((_, b), n)| Link::new("▣", b, format!("{n} calls"), format!("module:{b}"))).collect();
                let mut sections = vec![Section::Stats(vec![
                    (files.len().to_string(), "files".into()),
                    (files.iter().map(|&f| self.idx.symbols_in(f).len()).sum::<usize>().to_string(), "symbols".into()),
                    (self.changed_in(&files).to_string(), "changed".into()),
                ])];
                sections.push(Section::Actions(vec![Chip::new("Open the module", format!("module:{m}")).primary()]));
                sections.push(Section::Links("Files".into(), links));
                if !ins.is_empty() {
                    sections.push(Section::Links("Used by".into(), ins));
                }
                if !outs.is_empty() {
                    sections.push(Section::Links("Uses".into(), outs));
                }
                Inspect { kind: "module".into(), title: m.clone(), subtitle: String::new(), sections }
            }
        })
    }

    fn activity(&mut self, acts: &[Activity]) -> bool {
        let root = format!("{}/", self.idx.root.to_string_lossy().trim_end_matches('/'));
        let mut wrote = false;
        let mut hit = false;
        for a in acts {
            let Some(rel) = a.path.strip_prefix(&root) else { continue };
            self.busy.insert(rel.to_string(), (Instant::now(), a.writes()));
            wrote |= a.writes();
            hit = true;
        }
        if wrote {
            // re-read the code and what the session wrote, keeping where the user is
            let keep_file = match &self.level {
                Level::File(f) => Some(self.idx.files[*f].path.clone()),
                _ => None,
            };
            self.idx = atlas::build(&self.idx.root.clone());
            if let Some(s) = &self.session {
                self.prov = Provenance::load(s, &self.idx.root);
            }
            if let Some(p) = keep_file {
                self.level = self.idx.file_of(&p).map(Level::File).unwrap_or(Level::System);
            }
            self.selected = None;
            self.tour = None;
            self.relayout();
        }
        hit
    }
}

/// Seconds on a shared clock, for pulses.
fn at_pulse() -> f64 {
    thread_local!(static T0: Instant = Instant::now());
    T0.with(|t| t.elapsed().as_secs_f64())
}
