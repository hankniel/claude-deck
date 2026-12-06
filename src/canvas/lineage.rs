//! `.lineage` — data lineage drawn like Databricks Unity Catalog, in a compact text format:
//!
//! ```text
//! title: Orders pipeline
//! focus: main.silver.orders                       # highlighted, like the table you opened
//! main.bronze.orders   table     id, user_id, amount:decimal, ts
//! etl/clean_orders     notebook
//! nightly_etl          job
//! main.bronze.orders, main.bronze.fx > etl/clean_orders > main.silver.orders > sales_dash
//! main.silver.orders.amount_usd < main.bronze.orders.amount, main.bronze.fx.rate
//! ```
//!
//! Lines are declarations (`name [kind] [columns] [{rows: 48.2M, fresh: 5m, owner: data, late}]`), edges (`a, b > c > d`, `->` works too) or
//! column lineage (`target.col < source.col, …`). Any name used only in an edge is a table.
//! Kinds: table view mv streaming notebook job pipeline dashboard query model volume file external.

use std::collections::HashSet;

pub const KINDS: &[&str] = &[
    "table", "view", "mv", "streaming", "notebook", "job", "pipeline", "dashboard", "query", "model", "volume", "file",
    "external", "source",
];

#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    pub name: String,
    pub ty: String,
}

#[derive(Clone, Debug)]
pub struct Node {
    pub name: String,
    pub kind: String,
    pub columns: Vec<Column>,
    pub stats: Stats,
}

/// Optional facts about an entity, from `{…}` at the end of its declaration.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    pub rows: String,
    pub fresh: String,
    pub owner: String,
    /// "ok", "late" or "failed" (empty: unknown).
    pub status: String,
}

fn parse_stats(body: &str) -> Stats {
    let mut st = Stats::default();
    for part in body.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        match part.split_once(':') {
            Some((k, v)) => {
                let v = v.trim().to_string();
                match k.trim().to_ascii_lowercase().as_str() {
                    "rows" => st.rows = v,
                    "fresh" | "freshness" | "updated" => st.fresh = v,
                    "owner" => st.owner = v,
                    "status" => st.status = v.to_ascii_lowercase(),
                    _ => {}
                }
            }
            None => {
                let w = part.to_ascii_lowercase();
                if ["ok", "late", "failed", "stale"].contains(&w.as_str()) {
                    st.status = if w == "stale" { "late".into() } else { w };
                }
            }
        }
    }
    st
}

/// Kinds that transform data rather than hold it: drawn as labels on links when folded.
pub fn is_process(kind: &str) -> bool {
    matches!(kind, "notebook" | "job" | "pipeline")
}

impl Node {
    /// ("main.bronze", "orders") for three-part names, ("etl", "clean") for paths.
    pub fn split_name(&self) -> (String, String) {
        let n = self.name.trim_end_matches('/');
        if let Some(i) = n.rfind('/') {
            return (n[..i].to_string(), n[i + 1..].to_string());
        }
        if ["notebook", "job", "pipeline", "dashboard", "query", "model", "external", "source"].contains(&self.kind.as_str()) {
            return (String::new(), n.to_string());
        }
        match n.rfind('.') {
            Some(i) => (n[..i].to_string(), n[i + 1..].to_string()),
            None => (String::new(), n.to_string()),
        }
    }

    /// "silver" for main.silver.orders: the schema of a three-part data name.
    pub fn layer(&self) -> Option<String> {
        if !self.is_data() {
            return None;
        }
        let parts: Vec<&str> = self.name.split('.').collect();
        (parts.len() >= 3).then(|| parts[parts.len() - 2].to_string())
    }

    pub fn is_data(&self) -> bool {
        matches!(self.kind.as_str(), "table" | "view" | "mv" | "streaming" | "volume" | "file")
    }

    pub fn column(&self, name: &str) -> Option<usize> {
        self.columns.iter().position(|c| c.name == name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColEdge {
    pub from: (usize, usize),
    pub to: (usize, usize),
}

#[derive(Clone, Debug, Default)]
pub struct Lineage {
    pub title: String,
    pub focus: Option<usize>,
    pub nodes: Vec<Node>,
    pub edges: Vec<(usize, usize)>,
    pub col_edges: Vec<ColEdge>,
    pub errors: Vec<String>,
}

impl Lineage {
    pub fn index(&self, name: &str) -> Option<usize> {
        self.nodes.iter().position(|n| n.name == name)
    }

    fn node(&mut self, name: &str, kind: Option<&str>) -> usize {
        if let Some(i) = self.index(name) {
            if let Some(k) = kind {
                self.nodes[i].kind = k.to_string();
            }
            return i;
        }
        self.nodes.push(Node { name: name.to_string(), kind: kind.unwrap_or("table").to_string(), columns: vec![], stats: Stats::default() });
        self.nodes.len() - 1
    }

    fn add_edge(&mut self, a: usize, b: usize) {
        if a != b && !self.edges.contains(&(a, b)) {
            self.edges.push((a, b));
        }
    }

    /// Everything upstream (sources) and downstream (consumers) of `i`.
    pub fn related(&self, i: usize) -> (HashSet<usize>, HashSet<usize>) {
        let walk = |forward: bool| {
            let mut seen = HashSet::new();
            let mut stack = vec![i];
            while let Some(x) = stack.pop() {
                for &(a, b) in &self.edges {
                    let (from, to) = if forward { (a, b) } else { (b, a) };
                    if from == x && seen.insert(to) {
                        stack.push(to);
                    }
                }
            }
            seen
        };
        (walk(false), walk(true))
    }

    /// Column-level closure: every column feeding or fed by (node, col).
    pub fn column_related(&self, at: (usize, usize)) -> HashSet<(usize, usize)> {
        let mut seen = self.column_walk(at, true);
        seen.extend(self.column_walk(at, false));
        seen.insert(at);
        seen
    }

    /// Columns downstream (`forward`) or upstream of (node, col), without it.
    pub fn column_walk(&self, at: (usize, usize), forward: bool) -> HashSet<(usize, usize)> {
        let mut seen = HashSet::new();
        let mut stack = vec![at];
        while let Some(x) = stack.pop() {
            for e in &self.col_edges {
                let (from, to) = if forward { (e.from, e.to) } else { (e.to, e.from) };
                if from == x && to != at && seen.insert(to) {
                    stack.push(to);
                }
            }
        }
        seen
    }
}

impl Lineage {
    /// The graph with jobs and notebooks folded into the links they sit on: nodes to hide, and
    /// links (from, to, the folded steps between them, in order). A process with nothing on one
    /// side stays a node.
    pub fn folded(&self) -> (Vec<bool>, Vec<(usize, usize, Vec<usize>)>) {
        let n = self.nodes.len();
        let ins = |i: usize| self.edges.iter().any(|e| e.1 == i);
        let outs = |i: usize| self.edges.iter().any(|e| e.0 == i);
        let hidden: Vec<bool> = (0..n).map(|i| is_process(&self.nodes[i].kind) && ins(i) && outs(i)).collect();
        let mut out: Vec<(usize, usize, Vec<usize>)> = vec![];
        for a in (0..n).filter(|&a| !hidden[a]) {
            // walk through hidden steps to the next shown nodes
            let mut stack: Vec<(usize, Vec<usize>)> = vec![(a, vec![])];
            let mut guard = 0;
            while let Some((x, via)) = stack.pop() {
                guard += 1;
                if guard > 10_000 {
                    break;
                }
                for &(f, t) in &self.edges {
                    if f != x || via.contains(&t) {
                        continue;
                    }
                    if hidden[t] {
                        let mut v = via.clone();
                        v.push(t);
                        stack.push((t, v));
                    } else if t != a && !out.iter().any(|e| e.0 == a && e.1 == t && e.2 == via) {
                        out.push((a, t, via.clone()));
                    }
                }
            }
        }
        (hidden, out)
    }
}

/// The name a column of the diagram (one layout rank) is known by: the schema most of its
/// data entities share ("bronze", "silver"…), when at least half of them share it.
pub fn lane_label(nodes: &[&Node]) -> Option<String> {
    let layers: Vec<String> = nodes.iter().filter_map(|n| n.layer()).collect();
    let mut best: Option<(String, usize)> = None;
    for l in &layers {
        let n = layers.iter().filter(|x| *x == l).count();
        if best.as_ref().is_none_or(|b| n > b.1) {
            best = Some((l.clone(), n));
        }
    }
    best.filter(|(_, n)| *n * 2 >= nodes.len()).map(|(l, _)| l)
}


fn strip_comment(line: &str) -> &str {
    let b = line.as_bytes();
    for i in 0..b.len() {
        if b[i] == b'#' && (i == 0 || b[i - 1].is_ascii_whitespace()) {
            return &line[..i];
        }
    }
    line
}

fn split_list(s: &str) -> Vec<String> {
    s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}

fn column(spec: &str) -> Column {
    match spec.split_once(':') {
        Some((n, t)) => Column { name: n.trim().into(), ty: t.trim().into() },
        None => Column { name: spec.trim().into(), ty: String::new() },
    }
}

pub fn parse(text: &str) -> Lineage {
    let mut l = Lineage::default();
    let mut focus = None;
    let mut col_lines: Vec<(usize, String, Vec<String>)> = vec![];
    for (no, raw) in text.lines().enumerate() {
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if let Some(t) = line.strip_prefix("title:") {
            l.title = t.trim().to_string();
            continue;
        }
        if let Some(f) = line.strip_prefix("focus:") {
            focus = Some(f.trim().to_string());
            continue;
        }
        if let Some((target, sources)) = line.split_once(" < ").or_else(|| line.split_once("<-")) {
            col_lines.push((no + 1, target.trim().to_string(), split_list(sources)));
            continue;
        }
        if line.contains('>') {
            let steps: Vec<Vec<String>> = line.split("->").flat_map(|p| p.split('>')).map(split_list).collect();
            if steps.iter().any(|s| s.is_empty()) {
                l.errors.push(format!("line {}: empty step in {line}", no + 1));
                continue;
            }
            let ids: Vec<Vec<usize>> = steps.iter().map(|s| s.iter().map(|n| l.node(n, None)).collect()).collect();
            for w in ids.windows(2) {
                for &a in &w[0] {
                    for &b in &w[1] {
                        l.add_edge(a, b);
                    }
                }
            }
            continue;
        }
        // declaration: name [kind] [columns] [{stats}]
        let (line, stats) = match (line.rfind('{'), line.ends_with('}')) {
            (Some(o), true) => (line[..o].trim_end(), Some(parse_stats(&line[o + 1..line.len() - 1]))),
            _ => (line, None),
        };
        let mut it = line.splitn(2, char::is_whitespace);
        let name = it.next().unwrap_or("").to_string();
        let rest = it.next().unwrap_or("").trim();
        let (kind, cols) = match rest.split_once(char::is_whitespace) {
            Some((k, c)) if KINDS.contains(&k) => (Some(k), c.trim()),
            _ if KINDS.contains(&rest) => (Some(rest), ""),
            _ => (None, rest),
        };
        let i = l.node(&name, kind);
        if let Some(st) = stats {
            l.nodes[i].stats = st;
        }
        for c in split_list(cols) {
            let c = column(&c);
            if l.nodes[i].column(&c.name).is_none() {
                l.nodes[i].columns.push(c);
            }
        }
    }

    // Column references: the longest known node name followed by ".col"; else all but the last part.
    let resolve = |l: &mut Lineage, r: &str| -> Option<(usize, usize)> {
        let mut best: Option<usize> = None;
        for (i, n) in l.nodes.iter().enumerate() {
            if r.len() > n.name.len() + 1 && r.starts_with(&n.name) && r.as_bytes()[n.name.len()] == b'.' {
                if best.is_none_or(|b| l.nodes[b].name.len() < n.name.len()) {
                    best = Some(i);
                }
            }
        }
        let (ni, col) = match best {
            Some(i) => (i, r[l.nodes[i].name.len() + 1..].to_string()),
            None => {
                let (t, c) = r.rsplit_once('.')?;
                (l.node(t, None), c.to_string())
            }
        };
        let ci = match l.nodes[ni].column(&col) {
            Some(c) => c,
            None => {
                l.nodes[ni].columns.push(Column { name: col, ty: String::new() });
                l.nodes[ni].columns.len() - 1
            }
        };
        Some((ni, ci))
    };
    for (no, target, sources) in col_lines {
        let Some(to) = resolve(&mut l, &target) else {
            l.errors.push(format!("line {no}: expected table.column, got {target}"));
            continue;
        };
        for s in sources {
            let Some(from) = resolve(&mut l, &s) else {
                l.errors.push(format!("line {no}: expected table.column, got {s}"));
                continue;
            };
            let ce = ColEdge { from, to };
            if !l.col_edges.contains(&ce) {
                l.col_edges.push(ce);
            }
            // Tables linked by columns are linked, unless already through something in between.
            let (up, _) = l.related(to.0);
            if from.0 != to.0 && !up.contains(&from.0) {
                l.add_edge(from.0, to.0);
            }
        }
    }
    l.focus = focus.and_then(|f| l.index(&f));
    l
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_and_folded_jobs() {
        let l = parse(
            "main.bronze.orders table id {rows: 48.2M, fresh: 5m, owner: data}\n\
             main.silver.orders table {rows: 47.9M, fresh: 3h, late}\n\
             etl/clean notebook\n\
             nightly job\n\
             main.bronze.orders > etl/clean > nightly > main.silver.orders > dash\n\
             dash dashboard",
        );
        let id = |n: &str| l.nodes.iter().position(|x| x.name == n).unwrap();
        assert_eq!(l.nodes[id("main.bronze.orders")].stats, Stats { rows: "48.2M".into(), fresh: "5m".into(), owner: "data".into(), status: String::new() });
        assert_eq!(l.nodes[id("main.silver.orders")].stats.status, "late");
        assert_eq!(l.nodes[id("main.bronze.orders")].columns.len(), 1);
        let (hidden, links) = l.folded();
        assert!(hidden[id("etl/clean")] && hidden[id("nightly")]);
        assert!(!hidden[id("dash")]);
        assert!(links.contains(&(id("main.bronze.orders"), id("main.silver.orders"), vec![id("etl/clean"), id("nightly")])));
        assert!(links.contains(&(id("main.silver.orders"), id("dash"), vec![])));
        assert_eq!(links.len(), 2);
    }

    #[test]
    fn lanes_and_column_direction() {
        let l = parse(
            "kafka.orders external\n\
             main.bronze.orders table id, amount\n\
             main.bronze.fx table rate\n\
             main.silver.orders table amount_usd\n\
             kafka.orders > main.bronze.orders\n\
             main.bronze.orders, main.bronze.fx > main.silver.orders\n\
             main.silver.orders.amount_usd < main.bronze.orders.amount, main.bronze.fx.rate",
        );
        let id = |n: &str| l.nodes.iter().position(|x| x.name == n).unwrap();
        let (bo, fx, so) = (id("main.bronze.orders"), id("main.bronze.fx"), id("main.silver.orders"));
        assert_eq!(l.nodes[bo].layer().as_deref(), Some("bronze"));
        assert_eq!(l.nodes[id("kafka.orders")].layer(), None);
        assert_eq!(lane_label(&[&l.nodes[bo], &l.nodes[fx]]).as_deref(), Some("bronze"));
        assert_eq!(lane_label(&[&l.nodes[id("kafka.orders")]]), None);
        let up = l.column_walk((so, 0), false);
        assert_eq!(up, HashSet::from([(bo, 1), (fx, 0)]));
        assert!(l.column_walk((so, 0), true).is_empty());
        assert_eq!(l.column_walk((bo, 1), true), HashSet::from([(so, 0)]));
    }

    const EX: &str = "title: Orders\nfocus: main.silver.orders\n\
        main.bronze.orders table id, amount:decimal  # raw\n\
        etl/clean notebook\n\
        main.bronze.orders, main.bronze.fx > etl/clean > main.silver.orders -> dash\n\
        dash dashboard\n\
        main.silver.orders.amount_usd < main.bronze.orders.amount, main.bronze.fx.rate\n";

    #[test]
    fn parses_example() {
        let l = parse(EX);
        assert_eq!(l.title, "Orders");
        assert!(l.errors.is_empty(), "{:?}", l.errors);
        let silver = l.index("main.silver.orders").unwrap();
        assert_eq!(l.focus, Some(silver));
        assert_eq!(l.nodes[l.index("etl/clean").unwrap()].kind, "notebook");
        assert_eq!(l.nodes[l.index("dash").unwrap()].kind, "dashboard");
        assert_eq!(l.nodes[l.index("main.bronze.orders").unwrap()].columns[1].ty, "decimal");
        assert_eq!(l.edges.len(), 4); // no shortcut edge: bronze reaches silver through etl/clean
        assert_eq!(l.col_edges.len(), 2);
        let fx = l.index("main.bronze.fx").unwrap();
        assert_eq!(l.nodes[fx].columns[0].name, "rate");
        let (up, down) = l.related(silver);
        assert!(up.contains(&fx) && down.contains(&l.index("dash").unwrap()));
        assert_eq!(l.nodes[silver].split_name(), ("main.silver".into(), "orders".into()));
    }
}
