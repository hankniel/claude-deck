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
    /// A heading and monospaced text with a Copy button.
    Code(String, String),
    /// Buttons.
    Actions(Vec<Chip>),
}

pub struct Chip {
    pub label: String,
    /// Handed to `Model::act`; empty for an inert chip.
    pub action: String,
}

impl Chip {
    pub fn new(label: impl Into<String>, action: impl Into<String>) -> Chip {
        Chip { label: label.into(), action: action.into() }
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
        sc.set_width_request(310);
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
                Section::Code(heading, code) => {
                    let h = gtk::Box::new(gtk::Orientation::Horizontal, 6);
                    let hl = label(&heading.to_uppercase(), &["insp-h"]);
                    hl.set_hexpand(true);
                    h.append(&hl);
                    let copy = gtk::Button::with_label("Copy");
                    copy.add_css_class("insp-btn");
                    let text = code.clone();
                    copy.connect_clicked(move |b| {
                        b.clipboard().set_text(&text);
                        b.set_label("Copied");
                    });
                    h.append(&copy);
                    self.body.append(&h);
                    let l = label(&code, &["insp-code"]);
                    l.set_selectable(true);
                    l.set_wrap(true);
                    l.set_wrap_mode(gtk::pango::WrapMode::WordChar);
                    self.body.append(&l);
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
