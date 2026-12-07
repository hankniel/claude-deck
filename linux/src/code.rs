//! Read-only code: syntax colours from a small lexer (no GtkSourceView dependency), line numbers
//! in a gutter, a marked line, lines Claude just changed, Ctrl+F search and smooth scrolling.
//! Used for opened files and for the code cards in a diagram's inspector.

use gtk::prelude::*;
use gtk::{gdk, glib, pango};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Tok {
    Kw,
    Str,
    Num,
    Com,
    Ty,
    Func,
    Cons,
    Attr,
    Prop,
    Head,
}

const TOKS: [(Tok, &str); 10] = [
    (Tok::Kw, "kw"),
    (Tok::Str, "str"),
    (Tok::Num, "num"),
    (Tok::Com, "com"),
    (Tok::Ty, "ty"),
    (Tok::Func, "fn"),
    (Tok::Cons, "cons"),
    (Tok::Attr, "attr"),
    (Tok::Prop, "prop"),
    (Tok::Head, "head"),
];

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Code,
    /// key: value / key = value files
    Kv,
    Markdown,
    Plain,
}

struct Syn {
    name: &'static str,
    mode: Mode,
    line: &'static [&'static str],
    block: Option<(&'static str, &'static str)>,
    quotes: &'static str,
    triple: bool,
    kw: &'static [&'static str],
    cons: &'static [&'static str],
    /// `@decorator` (Python, TS, Java) or `#[attr]` (Rust)
    attr: Option<char>,
    ci: bool,
    json: bool,
}

const RUST_KW: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern", "fn", "for", "if", "impl", "in", "let", "loop", "match",
    "mod", "move", "mut", "pub", "ref", "return", "static", "struct", "super", "trait", "type", "unsafe", "use", "where", "while",
];
const PY_KW: &[&str] = &[
    "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if",
    "import", "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while", "with", "yield", "match", "case",
];
const JS_KW: &[&str] = &[
    "break", "case", "catch", "class", "const", "continue", "debugger", "default", "delete", "do", "else", "export", "extends", "finally", "for", "from",
    "function", "if", "import", "in", "instanceof", "let", "new", "of", "return", "static", "super", "switch", "throw", "try", "typeof", "var", "void",
    "while", "yield", "async", "await", "interface", "type", "enum", "implements", "private", "public", "protected", "readonly", "as", "declare",
    "namespace", "abstract", "keyof",
];
const GO_KW: &[&str] = &[
    "break", "case", "chan", "const", "continue", "default", "defer", "else", "fallthrough", "for", "func", "go", "goto", "if", "import", "interface",
    "map", "package", "range", "return", "select", "struct", "switch", "type", "var",
];
const C_KW: &[&str] = &[
    "auto", "break", "case", "catch", "class", "const", "continue", "default", "delete", "do", "else", "enum", "extends", "final", "for", "fun", "if",
    "implements", "import", "inline", "interface", "namespace", "new", "override", "package", "private", "protected", "public", "return", "sizeof",
    "static", "struct", "switch", "template", "this", "throw", "throws", "try", "typedef", "typename", "union", "using", "val", "var", "virtual",
    "void", "volatile", "when", "while", "object", "let", "guard", "func", "extension", "protocol", "#include", "#define", "#ifdef", "#ifndef",
    "#endif", "#pragma",
];
const SQL_KW: &[&str] = &[
    "select", "from", "where", "join", "left", "right", "inner", "outer", "full", "cross", "on", "and", "or", "not", "as", "group", "by", "order", "having",
    "limit", "insert", "into", "values", "update", "set", "delete", "create", "table", "view", "with", "union", "all", "distinct", "case", "when",
    "then", "else", "end", "is", "in", "exists", "between", "like", "partition", "over", "qualify", "merge", "using", "matched", "returning", "primary",
    "key", "references", "default", "alter", "drop", "if", "replace", "materialized", "asc", "desc", "interval", "lateral", "unique", "index",
];
const SH_KW: &[&str] = &[
    "if", "then", "else", "elif", "fi", "for", "while", "do", "done", "case", "esac", "function", "in", "return", "export", "local", "exit", "set",
    "unset", "source", "readonly", "shift",
];
const RB_KW: &[&str] = &[
    "def", "end", "class", "module", "if", "elsif", "else", "unless", "while", "until", "do", "return", "yield", "require", "include", "begin",
    "rescue", "ensure", "then", "case", "when", "and", "or", "not", "attr_reader", "attr_accessor", "local", "function", "for", "in", "repeat",
];

fn syn(ext: &str) -> Syn {
    let base = Syn {
        name: "Text",
        mode: Mode::Code,
        line: &["//"],
        block: Some(("/*", "*/")),
        quotes: "\"'",
        triple: false,
        kw: &[],
        cons: &["true", "false", "null"],
        attr: None,
        ci: false,
        json: false,
    };
    match ext {
        "rs" => Syn { name: "Rust", kw: RUST_KW, cons: &["true", "false", "self", "Self", "None", "Some", "Ok", "Err"], attr: Some('#'), ..base },
        "py" | "pyi" => Syn {
            name: "Python",
            line: &["#"],
            block: None,
            triple: true,
            kw: PY_KW,
            cons: &["True", "False", "None", "self", "cls"],
            attr: Some('@'),
            ..base
        },
        "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" => Syn {
            name: if ext.starts_with('t') { "TypeScript" } else { "JavaScript" },
            quotes: "\"'`",
            kw: JS_KW,
            cons: &["true", "false", "null", "undefined", "this", "NaN"],
            attr: Some('@'),
            ..base
        },
        "go" => Syn { name: "Go", quotes: "\"'`", kw: GO_KW, cons: &["true", "false", "nil", "iota"], ..base },
        "c" | "h" | "cc" | "cpp" | "hpp" | "cxx" | "java" | "kt" | "kts" | "cs" | "swift" | "scala" | "dart" => Syn {
            name: match ext {
                "java" => "Java",
                "kt" | "kts" => "Kotlin",
                "cs" => "C#",
                "swift" => "Swift",
                "scala" => "Scala",
                "dart" => "Dart",
                "c" | "h" => "C",
                _ => "C++",
            },
            kw: C_KW,
            cons: &["true", "false", "null", "nullptr", "NULL", "this", "self", "nil"],
            attr: Some('@'),
            ..base
        },
        "sql" | "hql" | "ddl" => Syn { name: "SQL", line: &["--"], quotes: "'", kw: SQL_KW, ci: true, ..base },
        "sh" | "bash" | "zsh" | "fish" | "env" => Syn { name: "Shell", line: &["#"], block: None, kw: SH_KW, cons: &["true", "false"], ..base },
        "rb" | "lua" => Syn { name: if ext == "rb" { "Ruby" } else { "Lua" }, line: if ext == "rb" { &["#"] } else { &["--"] }, block: None, kw: RB_KW, cons: &["true", "false", "nil", "self"], ..base },
        "json" | "jsonc" | "json5" | "ipynb" => Syn { name: "JSON", quotes: "\"", json: true, ..base },
        "yaml" | "yml" => Syn { name: "YAML", mode: Mode::Kv, line: &["#"], block: None, cons: &["true", "false", "null", "yes", "no", "~"], ..base },
        "toml" | "ini" | "cfg" | "conf" | "properties" => Syn { name: "TOML", mode: Mode::Kv, line: &["#", ";"], block: None, ..base },
        "css" | "scss" | "less" => Syn { name: "CSS", mode: Mode::Kv, line: &[], ..base },
        "md" | "markdown" => Syn { name: "Markdown", mode: Mode::Markdown, ..base },
        "html" | "htm" | "xml" | "svg" | "vue" => Syn { name: "Markup", line: &[], block: Some(("<!--", "-->")), cons: &[], ..base },
        "mmd" => Syn { name: "Mermaid", line: &["%%"], block: None, kw: &["flowchart", "graph", "subgraph", "end", "click", "classDef", "class", "sequenceDiagram", "participant", "note", "loop", "alt", "else"], ..base },
        "dbml" => Syn { name: "DBML", kw: &["Table", "Ref", "Enum", "TableGroup", "Note", "Project", "indexes"], cons: &["pk", "not", "null", "unique", "increment"], ..base },
        "dockerfile" => Syn { name: "Dockerfile", line: &["#"], block: None, kw: &["FROM", "RUN", "COPY", "ADD", "ENV", "ARG", "WORKDIR", "CMD", "ENTRYPOINT", "EXPOSE", "USER", "AS", "LABEL", "VOLUME"], ..base },
        _ => Syn { name: "Text", mode: Mode::Plain, ..base },
    }
}

/// The language name shown for a file extension ("Text" when there are no colours for it).
pub fn lang_name(ext: &str) -> &'static str {
    syn(ext).name
}

/// The extension that picks the colours: the real one, or a file name like Dockerfile/Makefile.
pub fn ext_of(path: &std::path::Path) -> String {
    let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    if name == "dockerfile" || name.starts_with("dockerfile.") {
        return "dockerfile".into();
    }
    if name == "makefile" || name.starts_with(".env") || name.ends_with("rc") && !name.contains('.') {
        return "sh".into();
    }
    path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn at(c: &[char], i: usize, s: &str) -> bool {
    let mut k = i;
    for ch in s.chars() {
        if c.get(k) != Some(&ch) {
            return false;
        }
        k += 1;
    }
    true
}

fn ident_start(ch: char) -> bool {
    ch.is_alphabetic() || ch == '_' || ch == '$'
}

fn ident(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_' || ch == '$'
}

/// Coloured spans as (start, end, kind), in char offsets.
pub fn lex(text: &str, ext: &str) -> Vec<(usize, usize, Tok)> {
    let s = syn(ext);
    let c: Vec<char> = text.chars().collect();
    let n = c.len();
    let mut out = vec![];
    if s.mode == Mode::Plain {
        return out;
    }
    let mut i = 0;
    let mut line_start = true;
    let mut in_fence = false;
    while i < n {
        let ch = c[i];
        if ch == '\n' {
            line_start = true;
            i += 1;
            continue;
        }
        if line_start {
            line_start = false;
            let mut j = i;
            while j < n && (c[j] == ' ' || c[j] == '\t') {
                j += 1;
            }
            let eol = (j..n).find(|&k| c[k] == '\n').unwrap_or(n);
            match s.mode {
                Mode::Markdown => {
                    if at(&c, j, "```") || at(&c, j, "~~~") {
                        in_fence = !in_fence;
                        out.push((i, eol, Tok::Com));
                        i = eol;
                        continue;
                    }
                    if in_fence {
                        out.push((i, eol, Tok::Str));
                        i = eol;
                        continue;
                    }
                    if c.get(j) == Some(&'#') {
                        out.push((j, eol, Tok::Head));
                        i = eol;
                        continue;
                    }
                    if c.get(j) == Some(&'>') {
                        out.push((j, eol, Tok::Com));
                        i = eol;
                        continue;
                    }
                }
                Mode::Kv => {
                    let mut k = j;
                    if c.get(k) == Some(&'-') && c.get(k + 1) == Some(&' ') {
                        k += 2;
                    }
                    if c.get(k) == Some(&'[') && ext != "yaml" && ext != "yml" {
                        let close = (k..eol).find(|&q| c[q] == ']').map(|q| q + 1).unwrap_or(eol);
                        out.push((k, close, Tok::Ty));
                        i = close;
                        continue;
                    }
                    // a key ends at ':' or '=' before any quote or space-separated value
                    let mut q = k;
                    while q < eol && (ident(c[q]) || matches!(c[q], '-' | '.' | '"' | '\'' | '@' | '*' | '/')) {
                        q += 1;
                    }
                    let mut r = q;
                    while r < eol && c[r] == ' ' {
                        r += 1;
                    }
                    if q > k && r < eol && (c[r] == ':' || c[r] == '=' || (ext.ends_with("ss") || ext == "css") && c[r] == '{') && !s.line.iter().any(|l| at(&c, k, l)) {
                        out.push((k, q, if c[r] == '{' { Tok::Ty } else { Tok::Prop }));
                        i = q;
                        continue;
                    }
                }
                _ => {}
            }
        }
        if s.mode == Mode::Markdown {
            if ch == '`' {
                let end = (i + 1..n).find(|&k| c[k] == '`' || c[k] == '\n').unwrap_or(n);
                if end < n && c[end] == '`' {
                    out.push((i, end + 1, Tok::Str));
                    i = end + 1;
                    continue;
                }
            }
            if at(&c, i, "**") {
                if let Some(end) = (i + 2..n.saturating_sub(1)).take_while(|&k| c[k] != '\n').find(|&k| at(&c, k, "**")) {
                    out.push((i, end + 2, Tok::Kw));
                    i = end + 2;
                    continue;
                }
            }
            i += 1;
            continue;
        }
        // comments
        if let Some(l) = s.line.iter().find(|l| at(&c, i, l)) {
            // '#' starts a comment only where it can't be a Rust attribute or a CSS colour
            let _ = l;
            let end = (i..n).find(|&k| c[k] == '\n').unwrap_or(n);
            out.push((i, end, Tok::Com));
            i = end;
            continue;
        }
        if let Some((a, b)) = s.block {
            if at(&c, i, a) {
                let mut k = i + a.chars().count();
                while k < n && !at(&c, k, b) {
                    k += 1;
                }
                let end = (k + b.chars().count()).min(n);
                out.push((i, end, Tok::Com));
                i = end;
                continue;
            }
        }
        // attributes and decorators
        if s.attr == Some('#') && ch == '#' && (c.get(i + 1) == Some(&'[') || (c.get(i + 1) == Some(&'!') && c.get(i + 2) == Some(&'['))) {
            let mut depth = 0;
            let mut k = i;
            while k < n {
                if c[k] == '[' {
                    depth += 1;
                } else if c[k] == ']' {
                    depth -= 1;
                    if depth == 0 {
                        k += 1;
                        break;
                    }
                }
                k += 1;
            }
            out.push((i, k, Tok::Attr));
            i = k;
            continue;
        }
        if s.attr == Some('@') && ch == '@' && c.get(i + 1).is_some_and(|&x| ident_start(x)) {
            let mut k = i + 1;
            while k < n && (ident(c[k]) || c[k] == '.') {
                k += 1;
            }
            out.push((i, k, Tok::Attr));
            i = k;
            continue;
        }
        // strings
        if s.quotes.contains(ch) {
            if ext == "rs" && ch == '\'' {
                // a char literal, not a lifetime
                let lit = c.get(i + 2) == Some(&'\'') || c.get(i + 1) == Some(&'\\');
                if !lit {
                    i += 1;
                    continue;
                }
            }
            let triple = s.triple && c.get(i + 1) == Some(&ch) && c.get(i + 2) == Some(&ch);
            let mut k = i + if triple { 3 } else { 1 };
            loop {
                if k >= n {
                    break;
                }
                if c[k] == '\\' {
                    k += 2;
                    continue;
                }
                if triple {
                    if c[k] == ch && c.get(k + 1) == Some(&ch) && c.get(k + 2) == Some(&ch) {
                        k += 3;
                        break;
                    }
                } else if c[k] == ch {
                    k += 1;
                    break;
                } else if c[k] == '\n' && ch != '`' {
                    break;
                }
                k += 1;
            }
            let k = k.min(n);
            // a JSON key is a string followed by ':'
            let mut r = k;
            while r < n && (c[r] == ' ' || c[r] == '\t') {
                r += 1;
            }
            let key = s.json && c.get(r) == Some(&':');
            // string prefixes: f"", r"", b""
            let start = if i > 0 && matches!(c[i - 1], 'f' | 'r' | 'b' | 'u' | 'F' | 'R' | 'B') && (i < 2 || !ident(c[i - 2])) { i - 1 } else { i };
            if start < i {
                if let Some(last) = out.last() {
                    if last.1 > start {
                        out.pop();
                    }
                }
            }
            out.push((start, k, if key { Tok::Prop } else { Tok::Str }));
            i = k;
            continue;
        }
        // numbers
        if ch.is_ascii_digit() && (i == 0 || !ident(c[i - 1])) {
            let mut k = i;
            while k < n && (c[k].is_ascii_alphanumeric() || c[k] == '_' || (c[k] == '.' && c.get(k + 1).is_some_and(|x| x.is_ascii_digit()))) {
                k += 1;
            }
            out.push((i, k, Tok::Num));
            i = k;
            continue;
        }
        // words
        if ident_start(ch) || (ch == '#' && ext != "css" && c.get(i + 1).is_some_and(|&x| x.is_alphabetic())) {
            let mut k = i + 1;
            while k < n && ident(c[k]) {
                k += 1;
            }
            let w: String = c[i..k].iter().collect();
            let is_kw = if s.ci { s.kw.iter().any(|x| x.eq_ignore_ascii_case(&w)) } else { s.kw.contains(&w.as_str()) };
            let mut r = k;
            while r < n && c[r] == ' ' {
                r += 1;
            }
            let after_dot = i > 0 && c[i - 1] == '.';
            let is_cons = if s.ci { s.cons.iter().any(|x| x.eq_ignore_ascii_case(&w)) } else { s.cons.contains(&w.as_str()) };
            let tok = if is_kw && !after_dot {
                Some(Tok::Kw)
            } else if is_cons {
                Some(Tok::Cons)
            } else if ext == "rs" && c.get(k) == Some(&'!') && c.get(k + 1) != Some(&'=') {
                out.push((i, k + 1, Tok::Func));
                i = k + 1;
                continue;
            } else if c.get(r) == Some(&'(') {
                Some(Tok::Func)
            } else if w.chars().next().is_some_and(|x| x.is_uppercase()) && w.chars().count() > 1 {
                if w.chars().all(|x| x.is_uppercase() || x.is_ascii_digit() || x == '_') {
                    Some(Tok::Cons)
                } else {
                    Some(Tok::Ty)
                }
            } else {
                None
            };
            if let Some(t) = tok {
                out.push((i, k, t));
            }
            i = k;
            continue;
        }
        i += 1;
    }
    out
}

fn hex(c: u32) -> String {
    format!("#{:06x}", c & 0xffffff)
}

/// Token colours for the light or dark look.
fn colours(dark: bool) -> [(&'static str, u32, bool, bool); 10] {
    // (tag, colour, italic, bold)
    if dark {
        [
            ("kw", 0xc792ea, false, false),
            ("str", 0xa5d6a7, false, false),
            ("num", 0xf2b27a, false, false),
            ("com", 0x6c7588, true, false),
            ("ty", 0xf0c674, false, false),
            ("fn", 0x82aaff, false, false),
            ("cons", 0xf78c6c, false, false),
            ("attr", 0x5fd3c4, false, false),
            ("prop", 0xff8a9a, false, false),
            ("head", 0x82aaff, false, true),
        ]
    } else {
        [
            ("kw", 0xa626a4, false, false),
            ("str", 0x2e7d32, false, false),
            ("num", 0xb45309, false, false),
            ("com", 0x8a8f98, true, false),
            ("ty", 0x9a6700, false, false),
            ("fn", 0x2f5fd0, false, false),
            ("cons", 0xc2410c, false, false),
            ("attr", 0x0f7b6c, false, false),
            ("prop", 0xc0264b, false, false),
            ("head", 0x2f5fd0, false, true),
        ]
    }
}

fn is_dark() -> bool {
    adw::StyleManager::default().is_dark()
}

fn accent() -> (f64, f64, f64) {
    let a = crate::theme::palette(is_dark()).accent;
    (((a >> 16) & 0xff) as f64 / 255.0, ((a >> 8) & 0xff) as f64 / 255.0, (a & 0xff) as f64 / 255.0)
}

fn rgba(c: u32, a: f64) -> String {
    format!("rgba({},{},{},{a})", (c >> 16) & 0xff, (c >> 8) & 0xff, c & 0xff)
}

fn style_tags(buf: &gtk::TextBuffer) {
    let dark = is_dark();
    let table = buf.tag_table();
    for (name, col, italic, bold) in colours(dark) {
        let tag = table.lookup(name).unwrap_or_else(|| {
            let t = gtk::TextTag::new(Some(name));
            table.add(&t);
            t
        });
        tag.set_foreground(Some(&hex(col)));
        tag.set_style(if italic { pango::Style::Italic } else { pango::Style::Normal });
        tag.set_weight(if bold { 700 } else { 400 });
    }
    let acc = crate::theme::palette(dark).accent;
    let set_bg = |name: &str, bg: String| {
        let tag = table.lookup(name).unwrap_or_else(|| {
            let t = gtk::TextTag::new(Some(name));
            table.add(&t);
            t
        });
        tag.set_paragraph_background(Some(&bg));
    };
    set_bg("mark", rgba(acc, if dark { 0.16 } else { 0.12 }));
    set_bg("cur", if dark { "rgba(255,255,255,0.045)".into() } else { "rgba(0,0,0,0.04)".into() });
    set_bg("fresh", if dark { "rgba(80,200,120,0.13)".into() } else { "rgba(40,160,80,0.12)".into() });
    // plain "=>" and "->": no ligatures in code
    if table.lookup("base").is_none() {
        let t = gtk::TextTag::new(Some("base"));
        t.set_font_features(Some("\"liga\" 0, \"calt\" 0"));
        table.add(&t);
        t.set_priority(0);
    }
    let m = table.lookup("match").unwrap_or_else(|| {
        let t = gtk::TextTag::new(Some("match"));
        table.add(&t);
        t
    });
    m.set_background(Some(if dark { "rgba(255,200,60,0.30)" } else { "rgba(255,190,0,0.40)" }));
    // marks sit under the colours; matches on top of everything
    m.set_priority(table.size() - 1);
}

#[derive(Clone)]
pub struct Code {
    pub root: gtk::Widget,
    pub view: gtk::TextView,
    scroll: Option<gtk::ScrolledWindow>,
    gutter: gtk::DrawingArea,
    ext: String,
    first: u32,
    mark: Rc<Cell<Option<i32>>>,
    cur: Rc<Cell<Option<i32>>>,
    fresh: Rc<RefCell<Vec<(i32, i32)>>>,
    gen: Rc<Cell<u32>>,
    matches: Rc<RefCell<Vec<(i32, i32)>>>,
    at_match: Rc<Cell<usize>>,
}

impl Code {
    /// `first` is the file line number of the text's first line. A compact view (inspector cards)
    /// wraps long lines and leaves scrolling to its parent; a full one scrolls on its own.
    pub fn new(text: &str, ext: &str, first: u32, compact: bool) -> Code {
        let buf = gtk::TextBuffer::new(None);
        style_tags(&buf);
        buf.set_text(text);
        let view = gtk::TextView::with_buffer(&buf);
        view.set_editable(false);
        view.set_cursor_visible(false);
        view.set_monospace(true);
        view.add_css_class("code-view");
        view.set_pixels_above_lines(1);
        view.set_pixels_below_lines(1);
        view.set_left_margin(12);
        view.set_right_margin(12);
        if compact {
            view.add_css_class("compact");
            view.set_wrap_mode(gtk::WrapMode::WordChar);
            // wrapped continuation lines hang to the right of the line's start
            view.set_left_margin(28);
            view.set_indent(-18);
            view.set_top_margin(8);
            view.set_bottom_margin(8);
        } else {
            view.set_wrap_mode(gtk::WrapMode::None);
            view.set_top_margin(10);
            view.set_bottom_margin(120);
        }
        let gutter = gtk::DrawingArea::new();
        gutter.add_css_class("code-gutter");
        if compact {
            gutter.add_css_class("compact");
        }
        view.set_gutter(gtk::TextWindowType::Left, Some(&gutter));
        let (root, scroll): (gtk::Widget, _) = if compact {
            (view.clone().upcast(), None)
        } else {
            let sc = gtk::ScrolledWindow::new();
            sc.set_vexpand(true);
            sc.set_hexpand(true);
            sc.set_child(Some(&view));
            sc.add_css_class("code-scroll");
            (sc.clone().upcast(), Some(sc))
        };
        let code = Code {
            root,
            view,
            scroll,
            gutter,
            ext: ext.to_string(),
            first,
            mark: Rc::new(Cell::new(None)),
            cur: Rc::new(Cell::new(None)),
            fresh: Rc::new(RefCell::new(vec![])),
            gen: Rc::new(Cell::new(0)),
            matches: Rc::new(RefCell::new(vec![])),
            at_match: Rc::new(Cell::new(0)),
        };
        code.size_gutter();
        // CSS fonts apply once the gutter is in a window: measure again then
        let (vw, full) = (code.view.downgrade(), !compact);
        code.gutter.connect_map(move |g| {
            if let Some(v) = vw.upgrade() {
                fit_gutter(g, first, v.buffer().line_count(), full);
            }
        });
        code.draw_gutter();
        code.highlight();
        if let Some(sc) = &code.scroll {
            let g = code.gutter.downgrade();
            sc.vadjustment().connect_value_changed(move |_| {
                if let Some(g) = g.upgrade() {
                    g.queue_draw();
                }
            });
            let g = code.gutter.downgrade();
            sc.vadjustment().connect_changed(move |_| {
                if let Some(g) = g.upgrade() {
                    g.queue_draw();
                }
            });
        }
        if !compact {
            // the clicked line gets a soft band and a bright number
            let (cur, g) = (code.cur.clone(), code.gutter.downgrade());
            buf.connect_cursor_position_notify(move |b| {
                let l = b.iter_at_offset(b.cursor_position()).line();
                if cur.get() == Some(l) {
                    return;
                }
                b.remove_tag_by_name("cur", &b.start_iter(), &b.end_iter());
                if let Some(s) = b.iter_at_line(l) {
                    let mut e = s;
                    e.forward_line();
                    b.apply_tag_by_name("cur", &s, &e);
                }
                cur.set(Some(l));
                if let Some(g) = g.upgrade() {
                    g.queue_draw();
                }
            });
        }
        // colours follow light/dark and theme changes
        let (b, g) = (buf.downgrade(), code.gutter.downgrade());
        crate::theme::watch(move || {
            let (Some(b), Some(g)) = (b.upgrade(), g.upgrade()) else { return false };
            style_tags(&b);
            g.queue_draw();
            true
        });
        code
    }

    pub fn buffer(&self) -> gtk::TextBuffer {
        self.view.buffer()
    }

    pub fn lines(&self) -> i32 {
        self.buffer().line_count()
    }

    fn size_gutter(&self) {
        fit_gutter(&self.gutter, self.first, self.lines(), self.scroll.is_some());
    }

    fn draw_gutter(&self) {
        let view = self.view.downgrade();
        let (first, mark, cur, fresh) = (self.first, self.mark.clone(), self.cur.clone(), self.fresh.clone());
        let full = self.scroll.is_some();
        self.gutter.set_draw_func(move |da, cr, w, _h| {
            let Some(v) = view.upgrade() else { return };
            let rect = v.visible_rect();
            let (mut it, _) = v.line_at_y(rect.y());
            let fg = da.color();
            let (ar, ag, ab) = accent();
            let fresh = fresh.borrow();
            let layout = da.create_pango_layout(None);
            loop {
                let (y, lh) = v.line_yrange(&it);
                if y > rect.y() + rect.height() {
                    break;
                }
                let (_, wy) = v.buffer_to_window_coords(gtk::TextWindowType::Left, 0, y);
                let l = it.line();
                if fresh.iter().any(|&(a, b)| l >= a && l < b) {
                    cr.set_source_rgba(0.31, 0.78, 0.47, 0.9);
                    cr.rectangle(w as f64 - 3.0, wy as f64, 3.0, lh as f64);
                    let _ = cr.fill();
                }
                layout.set_text(&(l as u32 + first).to_string());
                let (tw, th) = layout.pixel_size();
                // the first display line of a wrapped line carries the number
                let row = v.iter_location(&it).height().max(th);
                if mark.get() == Some(l) {
                    cr.set_source_rgba(ar, ag, ab, 1.0);
                } else if cur.get() == Some(l) {
                    cr.set_source_rgba(fg.red() as f64, fg.green() as f64, fg.blue() as f64, 0.9);
                } else {
                    cr.set_source_rgba(fg.red() as f64, fg.green() as f64, fg.blue() as f64, 0.32);
                }
                let right = if full { 14.0 } else { 8.0 };
                cr.move_to(w as f64 - tw as f64 - right, wy as f64 + ((row - th) as f64 / 2.0).max(0.0));
                pangocairo::functions::show_layout(cr, &layout);
                if !it.forward_line() {
                    break;
                }
            }
        });
    }

    /// Colour the text: small texts at once, big files in slices so the window stays responsive.
    fn highlight(&self) {
        let buf = self.buffer();
        let text = buf.text(&buf.start_iter(), &buf.end_iter(), false).to_string();
        buf.apply_tag_by_name("base", &buf.start_iter(), &buf.end_iter());
        let toks = lex(&text, &self.ext);
        let g = self.gen.get().wrapping_add(1);
        self.gen.set(g);
        let names: std::collections::HashMap<Tok, &str> = TOKS.into_iter().collect();
        let apply = move |b: &gtk::TextBuffer, part: &[(usize, usize, Tok)]| {
            for (s, e, t) in part {
                let (a, z) = (b.iter_at_offset(*s as i32), b.iter_at_offset(*e as i32));
                b.apply_tag_by_name(names[t], &a, &z);
            }
        };
        if toks.len() <= 6000 {
            apply(&buf, &toks);
            return;
        }
        let (b, gen) = (buf.downgrade(), self.gen.clone());
        let mut pos = 0;
        glib::idle_add_local(move || {
            let Some(b) = b.upgrade() else { return glib::ControlFlow::Break };
            if gen.get() != g {
                return glib::ControlFlow::Break;
            }
            let end = (pos + 5000).min(toks.len());
            apply(&b, &toks[pos..end]);
            pos = end;
            if pos >= toks.len() {
                glib::ControlFlow::Break
            } else {
                glib::ControlFlow::Continue
            }
        });
    }

    /// Replace the text (the file changed on disk), keeping the scroll position and painting
    /// the lines that changed.
    pub fn reload(&self, text: &str) {
        let buf = self.buffer();
        let old = buf.text(&buf.start_iter(), &buf.end_iter(), false).to_string();
        if old == text {
            return;
        }
        let v = self.scroll.as_ref().map(|s| s.vadjustment().value());
        buf.set_text(text);
        self.cur.set(None);
        self.size_gutter();
        self.highlight();
        if let Some(l) = self.mark.get() {
            self.mark_line(l as u32 + self.first);
        }
        let range = changed_lines(&old, text);
        *self.fresh.borrow_mut() = range.into_iter().collect();
        for (a, b) in self.fresh.borrow().iter() {
            if let (Some(s), Some(e)) = (buf.iter_at_line(*a), buf.iter_at_line(*b).or(Some(buf.end_iter()))) {
                buf.apply_tag_by_name("fresh", &s, &e);
            }
        }
        if let (Some(sc), Some(v)) = (&self.scroll, v) {
            let adj = sc.vadjustment();
            glib::idle_add_local_once(move || adj.set_value(v.min(adj.upper() - adj.page_size()).max(0.0)));
        }
        self.gutter.queue_draw();
    }

    /// Highlight file line `line` (accent band and number).
    pub fn mark_line(&self, line: u32) {
        let buf = self.buffer();
        buf.remove_tag_by_name("mark", &buf.start_iter(), &buf.end_iter());
        let l = line as i32 - self.first as i32;
        if let Some(s) = buf.iter_at_line(l) {
            let mut e = s;
            e.forward_line();
            buf.apply_tag_by_name("mark", &s, &e);
            self.mark.set(Some(l));
        }
        self.gutter.queue_draw();
    }

    /// Bring file line `line` to a third of the way down, gliding there when `animate`.
    pub fn scroll_to(&self, line: u32, animate: bool) {
        let Some(sc) = self.scroll.clone() else { return };
        let buf = self.buffer();
        let Some(it) = buf.iter_at_line(line as i32 - self.first as i32) else { return };
        // a mark waits for the lines to be measured (an iter does not); one named mark, reused
        let mark = match buf.mark("goto") {
            Some(m) => {
                buf.move_mark(&m, &it);
                m
            }
            None => buf.create_mark(Some("goto"), &it, true),
        };
        let view = self.view.clone();
        let settle = move || view.scroll_to_mark(&mark, 0.0, true, 0.0, 0.3);
        if !animate {
            settle();
            // the page may not be shown yet: again once it is laid out
            for ms in [120, 400] {
                let s = settle.clone();
                glib::timeout_add_local_once(std::time::Duration::from_millis(ms), s);
            }
            return;
        }
        let y = self.view.iter_location(&it).y() as f64;
        let adj = sc.vadjustment();
        let target = (y - adj.page_size() * 0.3).clamp(0.0, (adj.upper() - adj.page_size()).max(0.0));
        glide(&sc, &adj, target, settle);
    }

    /// Highlight every match of `q` (case-insensitive); returns how many.
    pub fn find(&self, q: &str) -> usize {
        let buf = self.buffer();
        buf.remove_tag_by_name("match", &buf.start_iter(), &buf.end_iter());
        let mut found = vec![];
        if !q.is_empty() {
            let text = buf.text(&buf.start_iter(), &buf.end_iter(), false).to_lowercase();
            let ql = q.to_lowercase();
            let mut from = 0;
            while let Some(p) = text[from..].find(&ql) {
                let b = from + p;
                let s = text[..b].chars().count() as i32;
                let e = s + ql.chars().count() as i32;
                found.push((s, e));
                from = b + ql.len().max(1);
                if found.len() >= 5000 {
                    break;
                }
            }
        }
        for (s, e) in &found {
            buf.apply_tag_by_name("match", &buf.iter_at_offset(*s), &buf.iter_at_offset(*e));
        }
        let n = found.len();
        *self.matches.borrow_mut() = found;
        self.at_match.set(usize::MAX);
        n
    }

    pub fn find_count(&self) -> usize {
        self.matches.borrow().len()
    }

    /// Go to the next (or previous) match; returns its 1-based position.
    pub fn next_match(&self, back: bool) -> Option<usize> {
        let m = self.matches.borrow();
        if m.is_empty() {
            return None;
        }
        let i = match (self.at_match.get(), back) {
            (usize::MAX, false) => 0,
            (usize::MAX, true) => m.len() - 1,
            (i, false) => (i + 1) % m.len(),
            (i, true) => (i + m.len() - 1) % m.len(),
        };
        self.at_match.set(i);
        let buf = self.buffer();
        let (s, e) = (buf.iter_at_offset(m[i].0), buf.iter_at_offset(m[i].1));
        buf.select_range(&s, &e);
        self.scroll_to(s.line() as u32 + self.first, true);
        Some(i + 1)
    }
}

fn fit_gutter(g: &gtk::DrawingArea, first: u32, lines: i32, full: bool) {
    let digits = (first as i32 + lines).max(10).to_string().len();
    let (w, _) = g.create_pango_layout(Some(&"0".repeat(digits))).pixel_size();
    g.set_content_width(w + if full { 26 } else { 16 });
}

/// Lines (0-based, end exclusive) of `new` that differ from `old`: the span between their
/// common start and common end.
fn changed_lines(old: &str, new: &str) -> Option<(i32, i32)> {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    let pre = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let suf = a[pre..].iter().rev().zip(b[pre..].iter().rev()).take_while(|(x, y)| x == y).count();
    let end = b.len() - suf;
    (end > pre).then_some((pre as i32, end as i32))
}

/// Ease the adjustment to `target` over ~260 ms.
fn glide(w: &impl IsA<gtk::Widget>, adj: &gtk::Adjustment, target: f64, done: impl Fn() + 'static) {
    let from = adj.value();
    let adj = adj.clone();
    let start = Rc::new(Cell::new(0i64));
    w.add_tick_callback(move |_, clock: &gdk::FrameClock| {
        let now = clock.frame_time();
        if start.get() == 0 {
            start.set(now);
        }
        let t = ((now - start.get()) as f64 / 260_000.0).min(1.0);
        let e = 1.0 - (1.0 - t).powi(3);
        adj.set_value(from + (target - from) * e);
        if t >= 1.0 {
            done();
            glib::ControlFlow::Break
        } else {
            glib::ControlFlow::Continue
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(src: &str, ext: &str) -> Vec<(String, Tok)> {
        let c: Vec<char> = src.chars().collect();
        lex(src, ext).into_iter().map(|(a, b, t)| (c[a..b].iter().collect(), t)).collect()
    }

    #[test]
    fn rust_tokens() {
        let k = kinds("#[derive(Debug)]\npub fn go<'a>(x: &'a str) -> Vec<u8> { println!(\"hi {}\", 'c'); 42 } // done", "rs");
        assert!(k.contains(&("#[derive(Debug)]".into(), Tok::Attr)));
        assert!(k.contains(&("pub".into(), Tok::Kw)));
        assert!(k.contains(&("go".into(), Tok::Func)) || k.contains(&("fn".into(), Tok::Kw)));
        assert!(k.contains(&("Vec".into(), Tok::Ty)));
        assert!(k.contains(&("println!".into(), Tok::Func)));
        assert!(k.contains(&("\"hi {}\"".into(), Tok::Str)));
        assert!(k.contains(&("'c'".into(), Tok::Str)));
        assert!(k.contains(&("42".into(), Tok::Num)), "{k:?}");
        assert!(k.contains(&("// done".into(), Tok::Com)));
        // a lifetime is not a string
        assert!(!k.iter().any(|(s, t)| *t == Tok::Str && s.contains("a str")));
    }

    #[test]
    fn python_and_sql() {
        let k = kinds("@cache\ndef f(x):\n    \"\"\"doc\n    more\"\"\"\n    return f\"{x}\" # c", "py");
        assert!(k.contains(&("@cache".into(), Tok::Attr)));
        assert!(k.contains(&("def".into(), Tok::Kw)));
        assert!(k.contains(&("\"\"\"doc\n    more\"\"\"".into(), Tok::Str)));
        assert!(k.contains(&("f\"{x}\"".into(), Tok::Str)));
        assert!(k.contains(&("# c".into(), Tok::Com)));
        let k = kinds("SELECT count(*) FROM t -- n\nwhere a = 'x'", "sql");
        assert!(k.contains(&("SELECT".into(), Tok::Kw)));
        assert!(k.contains(&("where".into(), Tok::Kw)));
        assert!(k.contains(&("count".into(), Tok::Func)));
        assert!(k.contains(&("-- n".into(), Tok::Com)));
    }

    #[test]
    fn kv_json_markdown() {
        let k = kinds("[package]\nname = \"x\"\n# c", "toml");
        assert!(k.contains(&("[package]".into(), Tok::Ty)));
        assert!(k.contains(&("name".into(), Tok::Prop)));
        let k = kinds("{\"a\": 1, \"b\": \"c\"}", "json");
        assert!(k.contains(&("\"a\"".into(), Tok::Prop)));
        assert!(k.contains(&("\"c\"".into(), Tok::Str)));
        let k = kinds("# Title\ntext `code` **bold**", "md");
        assert!(k.contains(&("# Title".into(), Tok::Head)));
        assert!(k.contains(&("`code`".into(), Tok::Str)));
    }

    #[test]
    fn changed_span() {
        assert_eq!(changed_lines("a\nb\nc", "a\nB\nc"), Some((1, 2)));
        assert_eq!(changed_lines("a\nc", "a\nb\nc"), Some((1, 2)));
        assert_eq!(changed_lines("a\nb", "a\nb"), None);
    }
}
