//! Code Atlas: a map of a code base built from the code itself (no LLM): files grouped into
//! modules, the functions and types they define, who calls whom, and — from the agent hooks —
//! which lines each prompt of a Claude session wrote.
//!
//! Symbols are read line by line per language (Rust, Python, TypeScript/JavaScript, Go, SQL/dbt).
//! Calls are matched by name: a name defined once (or in the same file) is a call target. This
//! is a heuristic map for reading, not a compiler: dynamic dispatch and same-named functions in
//! different files can be missed.

use crate::canvas::store;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Rust,
    Python,
    Script,
    Go,
    Sql,
}

impl Lang {
    pub fn of(path: &str) -> Option<Lang> {
        let ext = path.rsplit_once('.')?.1;
        Some(match ext {
            "rs" => Lang::Rust,
            "py" => Lang::Python,
            "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" => Lang::Script,
            "go" => Lang::Go,
            "sql" => Lang::Sql,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SymKind {
    Function,
    Type,
    Model,
}

#[derive(Clone, Debug)]
pub struct Symbol {
    pub name: String,
    pub kind: SymKind,
    pub file: usize,
    /// 1-based first and last line.
    pub line: u32,
    pub end: u32,
    /// The declaration line, trimmed.
    pub sig: String,
}

#[derive(Clone, Debug)]
pub struct File {
    /// Relative to the root, with '/'.
    pub path: String,
    pub module: String,
    pub lang: Lang,
    pub lines: u32,
}

#[derive(Default)]
pub struct Index {
    pub root: PathBuf,
    pub files: Vec<File>,
    pub symbols: Vec<Symbol>,
    /// (caller, callee) symbol indices, deduplicated.
    pub calls: Vec<(usize, usize)>,
    /// Files skipped because there were too many.
    pub truncated: bool,
}

const SKIP_DIRS: &[&str] =
    &["node_modules", "target", "dist", "build", ".git", ".venv", "venv", "__pycache__", "vendor", ".next", "out", "coverage", "site-packages"];
const MAX_FILES: usize = 4000;
const MAX_BYTES: u64 = 400_000;
/// Names too common to tell callers apart.
const NOISE: &[&str] = &[
    "new", "get", "set", "len", "push", "pop", "map", "into", "from", "clone", "unwrap", "default", "fmt", "to_string", "iter", "next", "main", "init",
    "run", "parse", "load", "save", "read", "write", "open", "close", "start", "stop", "update", "build", "test", "is_empty", "insert", "remove",
    "contains", "format", "print", "log", "str", "int", "list", "dict", "len", "type", "super", "self", "constructor", "render", "apply", "call",
    "append", "extend", "join", "split", "keys", "values", "items", "send", "emit", "then", "catch", "filter", "find", "reduce", "sort",
];

/// Files to index: `git ls-files` when it works, else a bounded walk.
fn list_files(root: &Path) -> Vec<String> {
    let git = std::process::Command::new("git").arg("-C").arg(root).args(["ls-files", "-co", "--exclude-standard"]).output();
    let mut out: Vec<String> = match git {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).lines().map(String::from).collect(),
        _ => {
            let mut v = vec![];
            let mut stack = vec![root.to_path_buf()];
            while let Some(d) = stack.pop() {
                let Ok(rd) = std::fs::read_dir(&d) else { continue };
                for e in rd.flatten() {
                    let p = e.path();
                    let name = e.file_name().to_string_lossy().to_string();
                    if p.is_dir() {
                        if !SKIP_DIRS.contains(&name.as_str()) && !name.starts_with('.') {
                            stack.push(p);
                        }
                    } else if let Ok(rel) = p.strip_prefix(root) {
                        v.push(rel.to_string_lossy().replace('\\', "/"));
                    }
                }
                if v.len() > MAX_FILES * 4 {
                    break;
                }
            }
            v
        }
    };
    out.retain(|p| Lang::of(p).is_some() && !p.split('/').any(|c| SKIP_DIRS.contains(&c)));
    out.sort();
    out
}

const MANIFESTS: &[&str] = &["Cargo.toml", "package.json", "go.mod", "pyproject.toml", "setup.py", "dbt_project.yml"];

/// Folder (relative, "" for the root) of the nearest package manifest above a file.
fn package_of(root: &Path, path: &str, cache: &mut HashMap<String, String>) -> String {
    let mut dir = module_of(path);
    if dir == "(root)" {
        return String::new();
    }
    let start = dir.clone();
    if let Some(p) = cache.get(&start) {
        return p.clone();
    }
    let found = loop {
        if MANIFESTS.iter().any(|m| root.join(&dir).join(m).exists()) {
            break dir;
        }
        match dir.rsplit_once('/') {
            Some((up, _)) => dir = up.to_string(),
            None => break String::new(),
        }
    };
    cache.insert(start, found.clone());
    found
}

/// The module a file belongs to: its folder.
pub fn module_of(path: &str) -> String {
    match path.rsplit_once('/') {
        Some((dir, _)) => dir.to_string(),
        None => "(root)".to_string(),
    }
}

fn ident_after<'a>(s: &'a str, kw: &str) -> Option<&'a str> {
    let rest = s.strip_prefix(kw)?;
    let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(rest.len());
    (end > 0).then(|| &rest[..end])
}

/// Strip leading modifiers (`pub`, `pub(crate)`, `export`, `async`…).
fn strip_mods(mut s: &str) -> &str {
    loop {
        let t = s.trim_start();
        let next = ["pub(crate) ", "pub(super) ", "pub ", "export default ", "export ", "async ", "unsafe ", "const fn", "static ", "private ", "public ", "protected ", "extern \"C\" "]
            .iter()
            .find_map(|m| if *m == "const fn" { t.strip_prefix("const ").filter(|r| r.starts_with("fn ")) } else { t.strip_prefix(m) });
        match next {
            Some(r) => s = r,
            None => return t,
        }
    }
}

/// Last line of a `{ … }` block starting on line `i` (0-based), by brace count.
fn brace_end(lines: &[&str], i: usize) -> usize {
    let mut depth = 0i32;
    let mut opened = false;
    for (k, l) in lines.iter().enumerate().skip(i) {
        let mut in_str: Option<char> = None;
        let mut prev = ' ';
        for c in l.chars() {
            match in_str {
                Some(q) if c == q && prev != '\\' => in_str = None,
                Some(_) => {}
                None if c == '"' || c == '`' => in_str = Some(c),
                None if c == '/' && prev == '/' => break,
                None if c == '{' => {
                    depth += 1;
                    opened = true;
                }
                None if c == '}' => depth -= 1,
                None => {}
            }
            prev = c;
        }
        if opened && depth <= 0 {
            return k;
        }
        if !opened && k > i + 3 {
            return i; // a declaration without a body
        }
    }
    lines.len().saturating_sub(1)
}

/// Last line of an indented Python block starting on line i.
fn indent_end(lines: &[&str], i: usize) -> usize {
    let ind = |l: &str| l.len() - l.trim_start().len();
    let base = ind(lines[i]);
    let mut last = i;
    for (k, l) in lines.iter().enumerate().skip(i + 1) {
        if l.trim().is_empty() {
            continue;
        }
        if ind(l) <= base {
            break;
        }
        last = k;
    }
    last
}

/// Symbols declared in one file.
pub fn symbols_of(lang: Lang, path: &str, text: &str) -> Vec<(String, SymKind, u32, u32, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = vec![];
    if lang == Lang::Sql {
        let stem = path.rsplit('/').next().unwrap_or(path).trim_end_matches(".sql").to_string();
        out.push((stem, SymKind::Model, 1, lines.len().max(1) as u32, String::new()));
        return out;
    }
    for (i, raw) in lines.iter().enumerate() {
        let t = raw.trim_start();
        if t.starts_with("//") || t.starts_with('#') || t.starts_with('*') {
            continue;
        }
        let s = strip_mods(t);
        let found: Option<(&str, SymKind)> = match lang {
            Lang::Rust => ident_after(s, "fn ")
                .map(|n| (n, SymKind::Function))
                .or_else(|| ["struct ", "enum ", "trait "].iter().find_map(|k| ident_after(s, k)).map(|n| (n, SymKind::Type))),
            Lang::Python => ident_after(s, "def ").map(|n| (n, SymKind::Function)).or_else(|| ident_after(s, "class ").map(|n| (n, SymKind::Type))),
            Lang::Go => {
                let s2 = s.strip_prefix("func ").map(|r| if r.starts_with('(') { r.split_once(')').map(|x| x.1.trim_start()).unwrap_or(r) } else { r });
                s2.and_then(|r| ident_after(&format!("x{r}"), "x").map(|n| n.to_string()))
                    .and_then(|n| t.find(n.as_str()).map(|p| &t[p..p + n.len()]))
                    .map(|n| (n, SymKind::Function))
                    .or_else(|| ident_after(s, "type ").filter(|_| s.contains(" struct") || s.contains(" interface")).map(|n| (n, SymKind::Type)))
            }
            Lang::Script => ident_after(s, "function ")
                .or_else(|| ident_after(s, "function* "))
                .map(|n| (n, SymKind::Function))
                .or_else(|| ident_after(s, "class ").or_else(|| ident_after(s, "interface ")).map(|n| (n, SymKind::Type)))
                .or_else(|| {
                    // const name = (…) => / function(…)
                    let r = ["const ", "let "].iter().find_map(|k| s.strip_prefix(k))?;
                    let n = ident_after(&format!("x{r}"), "x")?.to_string();
                    let after = r[n.len()..].trim_start();
                    let after = after.strip_prefix(':').map(|a| a.split_once('=').map(|x| x.1).unwrap_or("")).unwrap_or(after);
                    let v = after.trim_start().strip_prefix('=').unwrap_or("").trim_start();
                    let v = v.strip_prefix("async ").unwrap_or(v);
                    (v.starts_with('(') && (v.contains("=>") || lines.get(i + 1).is_some_and(|l| l.contains("=>"))) || v.starts_with("function"))
                        .then(|| t.find(n.as_str()).map(|p| (&t[p..p + n.len()], SymKind::Function)))
                        .flatten()
                })
                .or_else(|| {
                    // class methods: `  name(args) {`
                    let ind = raw.len() - t.len();
                    if ind == 0 || !t.ends_with('{') {
                        return None;
                    }
                    let n = ident_after(&format!("x{s}"), "x")?.to_string();
                    let rest = s[n.len()..].trim_start();
                    let kw = ["if", "for", "while", "switch", "catch", "return", "function", "else", "do", "try", "with"];
                    (rest.starts_with('(') && !kw.contains(&n.as_str())).then(|| t.find(n.as_str()).map(|p| (&t[p..p + n.len()], SymKind::Function))).flatten()
                }),
            Lang::Sql => None,
        };
        let Some((name, kind)) = found else { continue };
        let end = if lang == Lang::Python { indent_end(&lines, i) } else { brace_end(&lines, i) };
        let sig: String = t.trim_end_matches('{').trim().chars().take(140).collect();
        out.push((name.to_string(), kind, i as u32 + 1, end.max(i) as u32 + 1, sig));
    }
    out
}

/// Names called in a piece of code (identifier directly followed by '('), and dbt `ref('x')`.
fn called_names(text: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let c = b[i] as char;
        if c.is_ascii_alphabetic() || c == '_' {
            let s = i;
            while i < b.len() && ((b[i] as char).is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            let name = &text[s..i];
            let mut j = i;
            while j < b.len() && b[j] == b' ' {
                j += 1;
            }
            // skip a Rust turbofish or a `!` macro: name::<T>( / name!(
            if j < b.len() && b[j] == b'(' {
                out.insert(name.to_string());
                if name == "ref" {
                    let rest = &text[j + 1..];
                    let q = rest.trim_start();
                    if let Some(qc) = q.chars().next().filter(|c| *c == '\'' || *c == '"') {
                        if let Some(e) = q[1..].find(qc) {
                            out.insert(format!("dbt:{}", &q[1..1 + e]));
                        }
                    }
                }
            }
        } else {
            i += 1;
        }
    }
    out
}

/// Index a folder.
pub fn build(root: &Path) -> Index {
    let mut idx = Index { root: root.to_path_buf(), ..Default::default() };
    let mut paths = list_files(root);
    if paths.len() > MAX_FILES {
        paths.truncate(MAX_FILES);
        idx.truncated = true;
    }
    let mut texts: Vec<String> = vec![];
    for p in paths {
        let full = root.join(&p);
        if std::fs::metadata(&full).map(|m| m.len() > MAX_BYTES).unwrap_or(true) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&full) else { continue };
        let lang = Lang::of(&p).unwrap();
        let fi = idx.files.len();
        for (name, kind, line, end, sig) in symbols_of(lang, &p, &text) {
            idx.symbols.push(Symbol { name, kind, file: fi, line, end, sig });
        }
        idx.files.push(File { module: module_of(&p), path: p, lang, lines: text.lines().count() as u32 });
        texts.push(text);
    }
    // package of each file: the nearest folder with a manifest; a call may stay in its package
    // or reach a package above it (an app calling its core), never sideways or down
    let mut pkg_cache: HashMap<String, String> = HashMap::new();
    let pkgs: Vec<String> = idx.files.iter().map(|f| package_of(root, &f.path, &mut pkg_cache)).collect();
    let reachable = |from: usize, to: usize| {
        let (a, b) = (&pkgs[idx.symbols[from].file], &pkgs[idx.symbols[to].file]);
        a == b || b.is_empty() || a.starts_with(&format!("{b}/"))
    };
    // name → symbols
    let mut by_name: HashMap<&str, Vec<usize>> = HashMap::new();
    for (k, s) in idx.symbols.iter().enumerate() {
        by_name.entry(s.name.as_str()).or_default().push(k);
    }
    let mut calls = HashSet::new();
    for (k, s) in idx.symbols.iter().enumerate() {
        if s.kind == SymKind::Type {
            continue;
        }
        let lines: Vec<&str> = texts[s.file].lines().collect();
        let body = lines[(s.line as usize).saturating_sub(1)..(s.end as usize).min(lines.len())].join("\n");
        for name in called_names(&body) {
            let (name, dbt) = match name.strip_prefix("dbt:") {
                Some(n) => (n.to_string(), true),
                None => (name, false),
            };
            if !dbt && (NOISE.contains(&name.as_str()) || name == s.name) {
                continue;
            }
            let Some(cands) = by_name.get(name.as_str()) else { continue };
            let cands: Vec<usize> =
                cands.iter().copied().filter(|&c| c != k && (dbt == (idx.symbols[c].kind == SymKind::Model)) && reachable(k, c)).collect();
            let target = match cands.as_slice() {
                [one] => Some(*one),
                many => many.iter().copied().find(|&c| idx.symbols[c].file == s.file),
            };
            if let Some(t) = target {
                calls.insert((k, t));
            }
        }
    }
    let mut calls: Vec<(usize, usize)> = calls.into_iter().collect();
    calls.sort_unstable();
    idx.calls = calls;
    idx
}

impl Index {
    pub fn modules(&self) -> Vec<String> {
        let mut m: Vec<String> = self.files.iter().map(|f| f.module.clone()).collect();
        m.sort();
        m.dedup();
        m
    }

    pub fn files_in(&self, module: &str) -> Vec<usize> {
        (0..self.files.len()).filter(|&f| self.files[f].module == module).collect()
    }

    pub fn symbols_in(&self, file: usize) -> Vec<usize> {
        (0..self.symbols.len()).filter(|&s| self.symbols[s].file == file).collect()
    }

    pub fn callers(&self, s: usize) -> Vec<usize> {
        self.calls.iter().filter(|c| c.1 == s).map(|c| c.0).collect()
    }

    pub fn callees(&self, s: usize) -> Vec<usize> {
        self.calls.iter().filter(|c| c.0 == s).map(|c| c.1).collect()
    }

    /// Calls between groups (e.g. modules or files): ((from, to), how many), from ≠ to.
    pub fn group_edges<K: Eq + std::hash::Hash + Clone + Ord>(&self, key: impl Fn(usize) -> K) -> Vec<((K, K), usize)> {
        let mut m: HashMap<(K, K), usize> = HashMap::new();
        for &(a, b) in &self.calls {
            let (ka, kb) = (key(a), key(b));
            if ka != kb {
                *m.entry((ka, kb)).or_default() += 1;
            }
        }
        let mut v: Vec<((K, K), usize)> = m.into_iter().collect();
        v.sort();
        v
    }

    /// Callers and callees of a symbol in one or two lines, for a model's prompt.
    pub fn context(&self, s: usize) -> String {
        let list = |v: Vec<usize>| -> String {
            if v.is_empty() {
                return "none found".into();
            }
            v.iter().take(12).map(|&x| format!("{} ({})", self.symbols[x].name, self.files[self.symbols[x].file].path)).collect::<Vec<_>>().join(", ")
        };
        format!("Called by: {}\nCalls: {}", list(self.callers(s)), list(self.callees(s)))
    }

    pub fn file_of(&self, path: &str) -> Option<usize> {
        self.files.iter().position(|f| f.path == path)
    }

    /// Changed symbols in a reading order: what they call before what calls them.
    pub fn reading_order(&self, changed: &[usize]) -> Vec<usize> {
        let set: HashSet<usize> = changed.iter().copied().collect();
        let mut done: Vec<usize> = vec![];
        let mut seen = HashSet::new();
        fn visit(i: &Index, s: usize, set: &HashSet<usize>, seen: &mut HashSet<usize>, done: &mut Vec<usize>) {
            if !seen.insert(s) {
                return;
            }
            for c in i.callees(s) {
                if set.contains(&c) {
                    visit(i, c, set, seen, done);
                }
            }
            done.push(s);
        }
        for &s in changed {
            visit(self, s, &set, &mut seen, &mut done);
        }
        done
    }
}

/// Plain-text answers for the `claude-deck atlas` command (compact, for agents).
pub fn report(root: &Path, what: &str, name: &str) -> String {
    let idx = build(root);
    let loc = |s: usize| {
        let sy = &idx.symbols[s];
        format!("{}  {}:{}", sy.name, idx.files[sy.file].path, sy.line)
    };
    let named: Vec<usize> = (0..idx.symbols.len()).filter(|&s| idx.symbols[s].name == name).collect();
    let mut out = String::new();
    match what {
        "callers" | "callees" | "find" if named.is_empty() => out.push_str(&format!("no symbol named {name}\n")),
        "explain" => {
            for s in named {
                let sy = &idx.symbols[s];
                let path = &idx.files[sy.file].path;
                let text = std::fs::read_to_string(root.join(path)).unwrap_or_default();
                let code: String = text.lines().skip(sy.line as usize - 1).take((sy.end - sy.line + 1).min(200) as usize).collect::<Vec<_>>().join("\n");
                match summarize(path, &sy.name, &code, &idx.context(s)) {
                    Ok(t) => out.push_str(&format!("{}\n    {t}\n", loc(s))),
                    Err(e) => out.push_str(&format!("{}\n    (couldn't explain: {e:#})\n", loc(s))),
                }
            }
        }
        "find" => {
            for s in named {
                out.push_str(&format!("{}\n    {}\n", loc(s), idx.symbols[s].sig));
            }
        }
        "callers" | "callees" => {
            for s in named {
                out.push_str(&format!("{}:\n", loc(s)));
                let list = if what == "callers" { idx.callers(s) } else { idx.callees(s) };
                if list.is_empty() {
                    out.push_str("    (none found)\n");
                }
                for c in list {
                    out.push_str(&format!("    {}\n", loc(c)));
                }
            }
        }
        _ => {
            out.push_str(&format!(
                "{} files · {} symbols · {} calls{}\n",
                idx.files.len(),
                idx.symbols.len(),
                idx.calls.len(),
                if idx.truncated { " (truncated)" } else { "" }
            ));
            for m in idx.modules() {
                let files = idx.files_in(&m);
                let syms: usize = files.iter().map(|&f| idx.symbols_in(f).len()).sum();
                out.push_str(&format!("{m}: {} files, {syms} symbols\n", files.len()));
            }
            let edges = idx.group_edges(|s| idx.files[idx.symbols[s].file].module.clone());
            if !edges.is_empty() {
                out.push_str("module calls:\n");
                for ((a, b), n) in edges {
                    out.push_str(&format!("    {a} → {b} ({n})\n"));
                }
            }
        }
    }
    out
}

// ---------- short explanations by a small model (on request, cached by content) ----------

fn summary_key(path: &str, code: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut h);
    code.hash(&mut h);
    format!("{:016x}", h.finish())
}

fn summaries_file() -> PathBuf {
    crate::config::data_dir().join("atlas-summaries.json")
}

/// A cached explanation of this code, if one was made (the key changes when the code does).
pub fn cached_summary(path: &str, code: &str) -> Option<String> {
    let text = std::fs::read_to_string(summaries_file()).ok()?;
    let map: HashMap<String, String> = serde_json::from_str(&text).ok()?;
    map.get(&summary_key(path, code)).cloned()
}

/// Ask Claude Haiku (through the `claude` CLI, so the user's login) for a two-sentence
/// explanation of one function, and cache it. Blocking: run it off the UI thread.
/// `context`: what the atlas knows around it ("Called by: …\nCalls: …"), so the answer
/// doesn't have to guess.
pub fn summarize(path: &str, name: &str, code: &str, context: &str) -> anyhow::Result<String> {
    if let Some(s) = cached_summary(path, code) {
        return Ok(s);
    }
    let prompt = format!(
        "In at most two short sentences, say what `{name}` in {path} does and why it is called. \
         Plain words for someone new to this code base; no preamble, no markdown. Use only the code \
         and the facts below; don't speculate about what you can't see.\n\n{context}\n\n{code}"
    );
    // a throwaway folder and canvas home: the agent hooks of this one-off call stay out of the canvas
    let tmp = std::env::temp_dir().join("cc-deck-atlas-ask");
    std::fs::create_dir_all(&tmp)?;
    let out = std::process::Command::new("claude")
        .args(["-p", "--model", "haiku", &prompt])
        .current_dir(&tmp)
        .env("CANVAS_HOME", tmp.join("canvas"))
        .env_remove("CC_DECK_TAB")
        .stdin(std::process::Stdio::null())
        .output()?;
    if !out.status.success() {
        anyhow::bail!("claude -p failed: {}", String::from_utf8_lossy(&out.stderr).trim().chars().take(200).collect::<String>());
    }
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if text.is_empty() {
        anyhow::bail!("empty answer");
    }
    let file = summaries_file();
    let mut map: HashMap<String, String> =
        std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    map.insert(summary_key(path, code), text.clone());
    if let Some(d) = file.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    std::fs::write(&file, serde_json::to_string(&map)?)?;
    Ok(text)
}

// ---------- provenance: which prompt wrote which lines ----------

/// A prompt of the session (hook UserPromptSubmit).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Turn {
    pub n: u32,
    pub ts: i64,
    pub prompt: String,
}

/// Lines a tool wrote (hook PostToolUse on Edit / MultiEdit / Write).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Edit {
    pub ts: i64,
    pub turn: u32,
    pub path: String,
    pub start: u32,
    pub end: u32,
    /// The whole file was written.
    pub whole: bool,
}

pub fn record_turn(dir: &Path, prompt: &str) -> anyhow::Result<()> {
    let n = read_turns(dir).last().map(|t| t.n + 1).unwrap_or(1);
    let t = Turn { n, ts: store::now_ms(), prompt: prompt.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(300).collect() };
    append(dir, "turns", &serde_json::to_string(&t)?)
}

pub fn read_turns(dir: &Path) -> Vec<Turn> {
    read_lines(dir, "turns")
}

pub fn read_edits(dir: &Path) -> Vec<Edit> {
    read_lines(dir, "edits")
}

fn read_lines<T: serde::de::DeserializeOwned>(dir: &Path, name: &str) -> Vec<T> {
    std::fs::read_to_string(dir.join(name)).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

fn append(dir: &Path, name: &str, line: &str) -> anyhow::Result<()> {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(dir.join(name))?;
    writeln!(f, "{line}")?;
    Ok(())
}

/// Lines of `text` (1-based, inclusive) where `snippet` sits, if it does.
fn lines_of(text: &str, snippet: &str) -> Option<(u32, u32)> {
    if snippet.trim().is_empty() {
        return None;
    }
    let at = text.find(snippet)?;
    let start = text[..at].matches('\n').count() as u32 + 1;
    Some((start, start + snippet.trim_end_matches('\n').matches('\n').count() as u32))
}

/// From a PostToolUse hook input (after the tool ran): the lines it wrote.
pub fn edits_from_hook(input: &serde_json::Value, turn: u32, ts: i64) -> Vec<Edit> {
    let tool = store::json_str(input, "tool_name");
    let Some(ti) = input.get("tool_input") else { return vec![] };
    let path = ti.get("file_path").and_then(|v| v.as_str()).unwrap_or("").to_string();
    if path.is_empty() {
        return vec![];
    }
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let mk = |(start, end): (u32, u32), whole: bool| Edit { ts, turn, path: path.clone(), start, end, whole };
    match tool.as_str() {
        "Write" => vec![mk((1, text.lines().count().max(1) as u32), true)],
        "Edit" => ti.get("new_string").and_then(|v| v.as_str()).and_then(|s| lines_of(&text, s)).map(|r| vec![mk(r, false)]).unwrap_or_default(),
        "MultiEdit" => ti
            .get("edits")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|e| e.get("new_string")?.as_str()).filter_map(|s| lines_of(&text, s)).map(|r| mk(r, false)).collect())
            .unwrap_or_default(),
        _ => vec![],
    }
}

/// Record what an Edit/Write wrote (called by the PostToolUse hook).
pub fn record_edits(dir: &Path, input: &serde_json::Value) -> anyhow::Result<()> {
    let turn = read_turns(dir).last().map(|t| t.n).unwrap_or(0);
    for e in edits_from_hook(input, turn, store::now_ms()) {
        append(dir, "edits", &serde_json::to_string(&e)?)?;
    }
    Ok(())
}

/// What a session wrote, per file (relative to `root`): line → turn (newest edit wins), and
/// files written whole (new files).
#[derive(Default)]
pub struct Provenance {
    pub lines: HashMap<String, HashMap<u32, u32>>,
    pub whole: HashSet<String>,
    pub turns: Vec<Turn>,
}

impl Provenance {
    pub fn load(dir: &Path, root: &Path) -> Provenance {
        let mut p = Provenance { turns: read_turns(dir), ..Default::default() };
        let root = root.to_string_lossy().trim_end_matches('/').to_string();
        for e in read_edits(dir) {
            let Some(rel) = e.path.strip_prefix(&format!("{root}/")) else { continue };
            let m = p.lines.entry(rel.to_string()).or_default();
            for l in e.start..=e.end {
                m.insert(l, e.turn);
            }
            if e.whole {
                p.whole.insert(rel.to_string());
            }
        }
        p
    }

    /// Turns that wrote lines in [line, end] of a file, with how many lines each.
    pub fn turns_in(&self, path: &str, line: u32, end: u32) -> Vec<(u32, usize)> {
        let Some(m) = self.lines.get(path) else { return vec![] };
        let mut c: HashMap<u32, usize> = HashMap::new();
        for l in line..=end {
            if let Some(t) = m.get(&l) {
                *c.entry(*t).or_default() += 1;
            }
        }
        let mut v: Vec<(u32, usize)> = c.into_iter().collect();
        v.sort();
        v
    }

    /// "added" when every line of the range was written this session (or the file is new),
    /// "changed" when some were, None otherwise.
    pub fn status(&self, path: &str, line: u32, end: u32) -> Option<&'static str> {
        let n: usize = self.turns_in(path, line, end).iter().map(|t| t.1).sum();
        if n == 0 {
            return None;
        }
        if self.whole.contains(path) || n as u32 >= end - line + 1 {
            Some("added")
        } else {
            Some("changed")
        }
    }

    pub fn prompt(&self, turn: u32) -> Option<&str> {
        self.turns.iter().find(|t| t.n == turn).map(|t| t.prompt.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbols_per_language() {
        let rs = "pub struct A { x: u8 }\nimpl A {\n    pub fn quote(&self) -> u8 {\n        helper(1)\n    }\n}\nfn helper(x: u8) -> u8 {\n    x\n}\n";
        let s = symbols_of(Lang::Rust, "a.rs", rs);
        let names: Vec<(&str, u32, u32)> = s.iter().map(|x| (x.0.as_str(), x.2, x.3)).collect();
        assert_eq!(names, vec![("A", 1, 1), ("quote", 3, 5), ("helper", 7, 9)]);

        let py = "class Q:\n    def quote(self, items):\n        return compute(items)\n\ndef compute(items):\n    total = 0\n    return total\n";
        let s = symbols_of(Lang::Python, "q.py", py);
        let names: Vec<(&str, u32, u32)> = s.iter().map(|x| (x.0.as_str(), x.2, x.3)).collect();
        assert_eq!(names, vec![("Q", 1, 3), ("quote", 2, 3), ("compute", 5, 7)]);

        let ts = "export async function load(id: string) {\n  return fetchIt(id)\n}\nconst fetchIt = async (id) => {\n  return 1\n}\nclass Store {\n  get(id) {\n    if (x) {\n    }\n  }\n}\n";
        let s = symbols_of(Lang::Script, "a.ts", ts);
        let names: Vec<&str> = s.iter().map(|x| x.0.as_str()).collect();
        assert_eq!(names, vec!["load", "fetchIt", "Store", "get"]);

        let go = "func (s *Svc) Create(x int) error {\n\treturn save(x)\n}\nfunc save(x int) error {\n\treturn nil\n}\n";
        let names: Vec<String> = symbols_of(Lang::Go, "a.go", go).into_iter().map(|x| x.0).collect();
        assert_eq!(names, vec!["Create", "save"]);
    }

    #[test]
    fn index_calls_modules_and_order() {
        let dir = std::env::temp_dir().join(format!("ccd-atlas-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("app/pricing")).unwrap();
        std::fs::create_dir_all(dir.join("app/orders")).unwrap();
        std::fs::create_dir_all(dir.join("models")).unwrap();
        std::fs::write(dir.join("app/pricing/engine.py"), "def quote(items):\n    return apply_discounts(items)\n\ndef apply_discounts(x):\n    return x\n").unwrap();
        std::fs::write(dir.join("app/orders/service.py"), "from app.pricing.engine import quote\n\ndef create_order(req):\n    q = quote(req.items)\n    return q\n").unwrap();
        std::fs::write(dir.join("models/fct_orders.sql"), "select * from {{ ref('stg_orders') }}\n").unwrap();
        std::fs::write(dir.join("models/stg_orders.sql"), "select 1\n").unwrap();
        let idx = build(&dir);
        assert_eq!(idx.files.len(), 4);
        assert_eq!(idx.modules(), vec!["app/orders", "app/pricing", "models"]);
        let sym = |n: &str| idx.symbols.iter().position(|s| s.name == n).unwrap();
        assert!(idx.calls.contains(&(sym("create_order"), sym("quote"))));
        assert!(idx.calls.contains(&(sym("quote"), sym("apply_discounts"))));
        assert!(idx.calls.contains(&(sym("fct_orders"), sym("stg_orders"))));
        let me = idx.group_edges(|s| idx.files[idx.symbols[s].file].module.clone());
        assert!(me.contains(&(("app/orders".to_string(), "app/pricing".to_string()), 1)));
        let order = idx.reading_order(&[sym("create_order"), sym("quote"), sym("apply_discounts")]);
        assert_eq!(order, vec![sym("apply_discounts"), sym("quote"), sym("create_order")]);

        // provenance from hook inputs
        let sess = dir.join("session");
        std::fs::create_dir_all(&sess).unwrap();
        record_turn(&sess, "add a discount cap").unwrap();
        let path = dir.join("app/pricing/engine.py");
        let input = serde_json::json!({"tool_name": "Edit", "tool_input": {"file_path": path.to_string_lossy(), "new_string": "def apply_discounts(x):\n    return x"}});
        record_edits(&sess, &input).unwrap();
        let p = Provenance::load(&sess, &dir);
        assert_eq!(p.turns_in("app/pricing/engine.py", 1, 5), vec![(1, 2)]);
        assert_eq!(p.status("app/pricing/engine.py", 4, 5), Some("added"));
        assert_eq!(p.status("app/pricing/engine.py", 1, 5), Some("changed"));
        assert_eq!(p.status("app/pricing/engine.py", 1, 2), None);
        assert_eq!(p.prompt(1), Some("add a discount cap"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
