//! The side panel of a diagram: details of what is selected, as plain data a model returns
//! (`Model::inspect`), rendered here the same way for every kind of diagram. Chips and buttons
//! carry an action string the model handles (`Model::act`), e.g. "select:3".

use gtk::prelude::*;
use std::rc::Rc;

pub struct Inspect {
    /// "table", "column", "join"… shown as a small tag.
    pub kind: String,
    pub title: String,
    pub subtitle: String,
    pub sections: Vec<Section>,
}

pub enum Section {
    /// A paragraph.
    Note(String),
    /// A highlighted warning.
    Warn(String),
    /// Key / value rows.
    Facts(Vec<(String, String)>),
    /// Big numbers with a caption.
    Stats(Vec<(String, String)>),
    /// A heading and clickable chips.
    Chips(String, Vec<Chip>),
    /// Code with colours and line numbers, a Copy button, and (with `open`) a link to the file.
    Code(Code),
    /// A heading and rows that each lead somewhere (functions, files, modules).
    Links(String, Vec<Link>),
    /// A plain-words explanation, set apart from the facts.
    Explain(String),
    /// Buttons.
    Actions(Vec<Chip>),
}

pub struct Chip {
    pub label: String,
    /// Handed to `Model::act`; empty for an inert chip.
    pub action: String,
    /// The main button of a row of actions.
    pub primary: bool,
}

impl Chip {
    pub fn new(label: impl Into<String>, action: impl Into<String>) -> Chip {
        Chip { label: label.into(), action: action.into(), primary: false }
    }

    pub fn primary(mut self) -> Chip {
        self.primary = true;
        self
    }
}

pub struct Code {
    pub heading: String,
    pub text: String,
    /// File extension that picks the colours ("sql", "py"…).
    pub ext: String,
    /// Line number of the first line (1 for a snippet without a file).
    pub first: u32,
    /// Action for the heading link and "show all" (empty: none).
    pub open: String,
    /// Lines left out at the end.
    pub more: u32,
}

impl Code {
    pub fn sql(heading: impl Into<String>, text: impl Into<String>) -> Section {
        Section::Code(Code { heading: heading.into(), text: text.into(), ext: "sql".into(), first: 1, open: String::new(), more: 0 })
    }
}

pub struct Link {
    /// A short glyph: ƒ for a function, T for a type, a file or module mark…
    pub glyph: String,
    pub title: String,
    /// Dim text on the right (a file name, a count).
    pub sub: String,
    pub action: String,
    /// A small tag after the title (NEW, CHANGED).
    pub badge: String,
}

impl Link {
    pub fn new(glyph: impl Into<String>, title: impl Into<String>, sub: impl Into<String>, action: impl Into<String>) -> Link {
        Link { glyph: glyph.into(), title: title.into(), sub: sub.into(), action: action.into(), badge: String::new() }
    }

    pub fn badge(mut self, b: impl Into<String>) -> Link {
        self.badge = b.into();
        self
    }
}

pub struct Panel {
    pub root: gtk::Revealer,
    body: gtk::Box,
}

impl Panel {
    pub fn new() -> Panel {
        let body = gtk::Box::new(gtk::Orientation::Vertical, 6);
        body.add_css_class("insp");
        let sc = gtk::ScrolledWindow::new();
        sc.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        sc.set_child(Some(&body));
        sc.set_width_request(360);
        sc.add_css_class("insp-scroll");
        let root = gtk::Revealer::new();
        root.set_transition_type(gtk::RevealerTransitionType::SlideLeft);
        root.set_transition_duration(160);
        root.set_child(Some(&sc));
        root.set_reveal_child(false);
        // the header's spacer must not make the whole panel expand
        root.set_hexpand(false);
        sc.set_hexpand(false);
        Panel { root, body }
    }

    /// Show `ins` (or hide the panel for None). `act` runs a chip's action.
    pub fn show(&self, ins: Option<Inspect>, act: Rc<dyn Fn(String)>) {
        while let Some(c) = self.body.first_child() {
            self.body.remove(&c);
        }
        let Some(ins) = ins else {
            self.root.set_reveal_child(false);
            return;
        };
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let kind = label(&ins.kind.to_uppercase(), &["insp-kind"]);
        head.append(&kind);
        let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        head.append(&spacer);
        let close = gtk::Button::from_icon_name("window-close-symbolic");
        close.add_css_class("flat");
        close.add_css_class("insp-close");
        close.set_tooltip_text(Some("Clear selection (Esc)"));
        let a = act.clone();
        close.connect_clicked(move |_| a("clear".into()));
        head.append(&close);
        self.body.append(&head);
        let title = label(&ins.title, &["insp-title"]);
        title.set_wrap(true);
        title.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        title.set_selectable(true);
        self.body.append(&title);
        if !ins.subtitle.is_empty() {
            let s = label(&ins.subtitle, &["insp-sub"]);
            s.set_wrap(true);
            s.set_wrap_mode(gtk::pango::WrapMode::WordChar);
            self.body.append(&s);
        }
        for sec in ins.sections {
            match sec {
                Section::Note(t) => {
                    let l = label(&t, &["insp-note"]);
                    l.set_wrap(true);
                    self.body.append(&l);
                }
                Section::Warn(t) => {
                    let l = label(&format!("⚠  {t}"), &["insp-warn"]);
                    l.set_wrap(true);
                    self.body.append(&l);
                }
                Section::Facts(rows) => {
                    let g = gtk::Grid::new();
                    g.set_column_spacing(12);
                    g.set_row_spacing(4);
                    g.add_css_class("insp-facts");
                    for (i, (k, v)) in rows.iter().enumerate() {
                        g.attach(&label(k, &["insp-key"]), 0, i as i32, 1, 1);
                        let vl = label(v, &["insp-val"]);
                        vl.set_wrap(true);
                        vl.set_wrap_mode(gtk::pango::WrapMode::WordChar);
                        vl.set_selectable(true);
                        g.attach(&vl, 1, i as i32, 1, 1);
                    }
                    self.body.append(&g);
                }
                Section::Stats(items) => {
                    let b = gtk::Box::new(gtk::Orientation::Horizontal, 6);
                    b.set_homogeneous(true);
                    for (n, cap) in items {
                        let tile = gtk::Box::new(gtk::Orientation::Vertical, 0);
                        tile.add_css_class("insp-stat");
                        tile.append(&label(&n, &["insp-stat-n"]));
                        tile.append(&label(&cap, &["insp-stat-cap"]));
                        b.append(&tile);
                    }
                    self.body.append(&b);
                }
                Section::Chips(heading, chips) => {
                    self.body.append(&label(&heading.to_uppercase(), &["insp-h"]));
                    let fb = gtk::FlowBox::new();
                    fb.set_selection_mode(gtk::SelectionMode::None);
                    fb.set_max_children_per_line(12);
                    fb.set_row_spacing(4);
                    fb.set_column_spacing(4);
                    fb.set_homogeneous(false);
                    fb.set_halign(gtk::Align::Fill);
                    for c in chips {
                        fb.append(&chip(&c, &act));
                    }
                    self.body.append(&fb);
                }
                Section::Code(c) => {
                    let card = gtk::Box::new(gtk::Orientation::Vertical, 0);
                    card.add_css_class("insp-src");
                    let h = gtk::Box::new(gtk::Orientation::Horizontal, 4);
                    h.add_css_class("insp-src-head");
                    if c.open.is_empty() {
                        let hl = label(&c.heading, &["insp-src-title"]);
                        hl.set_hexpand(true);
                        hl.set_ellipsize(gtk::pango::EllipsizeMode::Start);
                        h.append(&hl);
                    } else {
                        let b = gtk::Button::new();
                        b.add_css_class("flat");
                        b.add_css_class("insp-src-link");
                        b.set_tooltip_text(Some("Open the file here"));
                        let bl = gtk::Box::new(gtk::Orientation::Horizontal, 6);
                        bl.append(&gtk::Image::from_icon_name("text-x-generic-symbolic"));
                        let hl = label(&c.heading, &["insp-src-title"]);
                        hl.set_ellipsize(gtk::pango::EllipsizeMode::Start);
                        bl.append(&hl);
                        b.set_child(Some(&bl));
                        b.set_hexpand(true);
                        b.set_halign(gtk::Align::Start);
                        let (a, o) = (act.clone(), c.open.clone());
                        b.connect_clicked(move |_| a(o.clone()));
                        h.append(&b);
                        let sp = gtk::Box::new(gtk::Orientation::Horizontal, 0);
                        sp.set_hexpand(true);
                        h.append(&sp);
                    }
                    let copy = gtk::Button::from_icon_name("edit-copy-symbolic");
                    copy.add_css_class("flat");
                    copy.add_css_class("insp-src-btn");
                    copy.set_tooltip_text(Some("Copy"));
                    let text = c.text.clone();
                    copy.connect_clicked(move |b| {
                        b.clipboard().set_text(&text);
                        b.set_icon_name("object-select-symbolic");
                    });
                    h.append(&copy);
                    card.append(&h);
                    let code = crate::code::Code::new(&c.text, &c.ext, c.first, true);
                    card.append(&code.root);
                    if c.more > 0 && !c.open.is_empty() {
                        let more = gtk::Button::with_label(&format!("Show all · {} more lines", c.more));
                        more.add_css_class("flat");
                        more.add_css_class("insp-src-more");
                        let (a, o) = (act.clone(), c.open.clone());
                        more.connect_clicked(move |_| a(o.clone()));
                        card.append(&more);
                    }
                    self.body.append(&card);
                }
                Section::Links(heading, links) => {
                    self.body.append(&label(&heading.to_uppercase(), &["insp-h"]));
                    let list = gtk::Box::new(gtk::Orientation::Vertical, 1);
                    list.add_css_class("insp-links");
                    for l in links {
                        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                        row.append(&label(&l.glyph, &["insp-link-glyph"]));
                        let t = label(&l.title, &["insp-link-title"]);
                        t.set_ellipsize(gtk::pango::EllipsizeMode::End);
                        row.append(&t);
                        if !l.badge.is_empty() {
                            row.append(&label(&l.badge, &["insp-badge", &format!("badge-{}", l.badge.to_lowercase())]));
                        }
                        let sp = gtk::Box::new(gtk::Orientation::Horizontal, 0);
                        sp.set_hexpand(true);
                        row.append(&sp);
                        let sub = label(&l.sub, &["insp-link-sub"]);
                        sub.set_ellipsize(gtk::pango::EllipsizeMode::Start);
                        sub.set_max_width_chars(18);
                        row.append(&sub);
                        if l.action.is_empty() {
                            row.add_css_class("insp-link");
                            list.append(&row);
                        } else {
                            let b = gtk::Button::new();
                            b.add_css_class("flat");
                            b.add_css_class("insp-link");
                            b.set_child(Some(&row));
                            let (a, ac) = (act.clone(), l.action.clone());
                            b.connect_clicked(move |_| a(ac.clone()));
                            list.append(&b);
                        }
                    }
                    self.body.append(&list);
                }
                Section::Explain(t) => {
                    let card = gtk::Box::new(gtk::Orientation::Vertical, 4);
                    card.add_css_class("insp-ai");
                    card.append(&label("✦ IN PLAIN WORDS", &["insp-ai-h"]));
                    let l = label("", &["insp-ai-text"]);
                    l.set_markup(&ticks_markup(&t));
                    l.set_wrap(true);
                    l.set_selectable(true);
                    card.append(&l);
                    self.body.append(&card);
                }
                Section::Actions(chips) => {
                    // buttons wrap onto more lines rather than widening the panel
                    let b = gtk::FlowBox::new();
                    b.set_selection_mode(gtk::SelectionMode::None);
                    b.set_max_children_per_line(4);
                    b.set_column_spacing(6);
                    b.set_row_spacing(6);
                    b.set_margin_top(6);
                    for c in chips {
                        let btn = gtk::Button::with_label(&c.label);
                        btn.add_css_class("insp-btn");
                        if c.primary {
                            btn.add_css_class("suggested-action");
                        }
                        btn.set_halign(gtk::Align::Start);
                        let a = act.clone();
                        btn.connect_clicked(move |_| a(c.action.clone()));
                        b.append(&btn);
                    }
                    self.body.append(&b);
                }
            }
        }
        self.root.set_reveal_child(true);
    }
}

fn label(t: &str, classes: &[&str]) -> gtk::Label {
    let l = gtk::Label::new(Some(t));
    l.set_xalign(0.0);
    for c in classes {
        l.add_css_class(c);
    }
    l
}

fn chip(c: &Chip, act: &Rc<dyn Fn(String)>) -> gtk::Widget {
    if c.action.is_empty() {
        let l = label(&c.label, &["insp-chip", "inert"]);
        l.set_halign(gtk::Align::Start);
        // long text (a prompt) wraps instead of widening the panel
        l.set_wrap(true);
        l.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        l.set_max_width_chars(38);
        return l.upcast();
    }
    let b = gtk::Button::with_label(&c.label);
    b.add_css_class("insp-chip");
    b.set_halign(gtk::Align::Start);
    if let Some(l) = b.child().and_downcast::<gtk::Label>() {
        l.set_ellipsize(gtk::pango::EllipsizeMode::End);
        l.set_max_width_chars(40);
    }
    let a = act.clone();
    let action = c.action.clone();
    b.connect_clicked(move |_| a(action.clone()));
    b.upcast()
}

/// `code` spans as monospace, the rest escaped.
fn ticks_markup(t: &str) -> String {
    t.split('`')
        .enumerate()
        .map(|(i, part)| {
            let e = gtk::glib::markup_escape_text(part);
            if i % 2 == 1 {
                format!("<span font_family=\"JetBrains Mono, monospace\" size=\"92%\">{e}</span>")
            } else {
                e.to_string()
            }
        })
        .collect()
}
