//! `.arch` — an architecture drawn as component cards (logo tile, role, facts) with data flowing
//! along the links, in the leanest text an agent can write:
//!
//! ```text
//! # Medallion Lakehouse
//! orders: Orders API {rate: 45MB/s}
//! silver: Silver Spark {cap: 65MB/s, cost: 2.5€/h}
//! [Ingestion] orders, oltp, kafka
//! orders, oltp > kafka > bronze-s3 > silver > gold-dbt > bi, api
//! orders > kafka: JSON
//! ```
//!
//! The first `#` line is the title; later ones and ` # …` tails are comments. A line with `>` is
//! a chain of links (`a, b > c` links each of a, b to c), with an optional `: label` for all of
//! them. `[Zone] a, b` groups components. Anything else declares one: `id[: Label] [{facts}]`.
//! Ids used only in links are components too. The kind and the product (Kafka, S3, dbt…) are read
//! from the id and label, so they are never written; `{kind: queue}` overrides the guess.

use super::flow::{Kind, Shape};

/// A product recognised from a component's words: its name, brand colour and kind.
pub struct Brand {
    pub name: &'static str,
    pub color: u32,
    /// Its logo from Simple Icons: one-colour SVG on a 24×24 view box.
    pub svg: Option<&'static str>,
    pub kind: Kind,
    keys: &'static [&'static str],
}

const fn b(name: &'static str, color: u32, svg: Option<&'static str>, kind: Kind, keys: &'static [&'static str]) -> Brand {
    Brand { name, color, svg, kind, keys }
}

/// Checked in order: the first product with a matching word wins.
pub const BRANDS: &[Brand] = &[
    b("Kafka", 0x8A8AA0, Some(include_str!("../../assets/brands/apachekafka.svg")), Kind::Queue, &["kafka", "msk", "redpanda"]),
    b("Kinesis", 0x8C4FFF, None, Kind::Queue, &["kinesis"]),
    b("Pub/Sub", 0x4285F4, Some(include_str!("../../assets/brands/googlepubsub.svg")), Kind::Queue, &["pubsub"]),
    b("RabbitMQ", 0xFF6600, Some(include_str!("../../assets/brands/rabbitmq.svg")), Kind::Queue, &["rabbitmq", "rabbit"]),
    b("SQS", 0xE7157B, None, Kind::Queue, &["sqs"]),
    b("Spark", 0xE25A1C, Some(include_str!("../../assets/brands/apachespark.svg")), Kind::Job, &["spark", "pyspark", "emr"]),
    b("Flink", 0xE6526F, Some(include_str!("../../assets/brands/apacheflink.svg")), Kind::Job, &["flink"]),
    b("dbt", 0xFF694B, None, Kind::Job, &["dbt"]),
    b("Airflow", 0x017CEE, Some(include_str!("../../assets/brands/apacheairflow.svg")), Kind::Job, &["airflow", "composer", "mwaa"]),
    b("Dagster", 0x7F56D9, None, Kind::Job, &["dagster"]),
    b("Airbyte", 0x615EFF, Some(include_str!("../../assets/brands/airbyte.svg")), Kind::Job, &["airbyte"]),
    b("Fivetran", 0x0073FF, None, Kind::Job, &["fivetran"]),
    b("Debezium", 0x91D443, None, Kind::Job, &["debezium"]),
    b("Databricks", 0xFF3621, Some(include_str!("../../assets/brands/databricks.svg")), Kind::Db, &["databricks"]),
    b("Snowflake", 0x29B5E8, Some(include_str!("../../assets/brands/snowflake.svg")), Kind::Db, &["snowflake"]),
    b("BigQuery", 0x669DF6, Some(include_str!("../../assets/brands/googlebigquery.svg")), Kind::Db, &["bigquery", "bq"]),
    b("Redshift", 0x8C4FFF, None, Kind::Db, &["redshift"]),
    b("ClickHouse", 0xFFCC01, Some(include_str!("../../assets/brands/clickhouse.svg")), Kind::Db, &["clickhouse"]),
    b("DuckDB", 0xFFF000, Some(include_str!("../../assets/brands/duckdb.svg")), Kind::Db, &["duckdb"]),
    b("PostgreSQL", 0x4169E1, Some(include_str!("../../assets/brands/postgresql.svg")), Kind::Db, &["postgres", "postgresql", "pg", "oltp"]),
    b("MySQL", 0x4479A1, Some(include_str!("../../assets/brands/mysql.svg")), Kind::Db, &["mysql", "mariadb"]),
    b("MongoDB", 0x47A248, Some(include_str!("../../assets/brands/mongodb.svg")), Kind::Db, &["mongo", "mongodb"]),
    b("Elasticsearch", 0x00BFB3, Some(include_str!("../../assets/brands/elasticsearch.svg")), Kind::Db, &["elasticsearch", "elastic", "opensearch"]),
    b("Redis", 0xFF4438, Some(include_str!("../../assets/brands/redis.svg")), Kind::Cache, &["redis", "valkey"]),
    b("S3", 0x7AA116, None, Kind::Storage, &["s3", "minio"]),
    b("GCS", 0x4285F4, Some(include_str!("../../assets/brands/googlecloudstorage.svg")), Kind::Storage, &["gcs"]),
    b("Iceberg", 0x4E8EE9, None, Kind::Storage, &["iceberg"]),
    b("Firebase", 0xFFCA28, Some(include_str!("../../assets/brands/firebase.svg")), Kind::External, &["firebase"]),
    b("Superset", 0x20A6C9, Some(include_str!("../../assets/brands/apachesuperset.svg")), Kind::Ui, &["superset"]),
    b("Looker", 0x4285F4, Some(include_str!("../../assets/brands/looker.svg")), Kind::Ui, &["looker"]),
    b("Metabase", 0x509EE3, Some(include_str!("../../assets/brands/metabase.svg")), Kind::Ui, &["metabase"]),
    b("Tableau", 0xE97627, None, Kind::Ui, &["tableau"]),
    b("Power BI", 0xF2C811, None, Kind::Ui, &["powerbi"]),
    b("Kubernetes", 0x326CE5, Some(include_str!("../../assets/brands/kubernetes.svg")), Kind::Service, &["kubernetes", "k8s", "gke", "eks"]),
    b("Cloud Run", 0x4285F4, Some(include_str!("../../assets/brands/googlecloud.svg")), Kind::Service, &["cloudrun"]),
    b("Lambda", 0xFF9900, None, Kind::Job, &["lambda"]),
    b("Claude", 0xD97757, Some(include_str!("../../assets/brands/claude.svg")), Kind::Model, &["claude", "anthropic"]),
];

#[derive(Clone, Debug)]
pub struct Node {
    pub id: String,
    pub label: String,
    pub kind: Kind,
    /// Index into `BRANDS`.
    pub brand: Option<usize>,
    /// `{key: value, flag}` in written order; a flag has an empty value.
    pub facts: Vec<(String, String)>,
    pub zone: Option<usize>,
}

impl Node {
    pub fn brand(&self) -> Option<&'static Brand> {
        self.brand.map(|b| &BRANDS[b])
    }

    pub fn fact(&self, key: &str) -> Option<&str> {
        self.facts.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Edge {
    pub from: usize,
    pub to: usize,
    pub label: String,
}

#[derive(Clone, Debug)]
pub struct Zone {
    pub name: String,
    pub members: Vec<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct Arch {
    pub title: String,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub zones: Vec<Zone>,
    pub errors: Vec<String>,
}

/// Where a component sits in the flow, from its links.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    Source,
    Step,
    Sink,
    Alone,
}

impl Role {
    pub fn name(self) -> &'static str {
        match self {
            Role::Source => "Source",
            Role::Step => "Step",
            Role::Sink => "Sink",
            Role::Alone => "Unlinked",
        }
    }
}

impl Arch {
    pub fn index(&self, id: &str) -> Option<usize> {
        self.nodes.iter().position(|n| n.id == id)
    }

    pub fn role(&self, i: usize) -> Role {
        let ins = self.edges.iter().any(|e| e.to == i);
        let outs = self.edges.iter().any(|e| e.from == i);
        match (ins, outs) {
            (false, true) => Role::Source,
            (true, false) => Role::Sink,
            (true, true) => Role::Step,
            (false, false) => Role::Alone,
        }
    }

    /// Everything upstream and downstream of `i`.
    pub fn related(&self, i: usize) -> (Vec<usize>, Vec<usize>) {
        let walk = |forward: bool| {
            let mut seen: Vec<usize> = vec![];
            let mut stack = vec![i];
            while let Some(x) = stack.pop() {
                for e in &self.edges {
                    let (a, b) = if forward { (e.from, e.to) } else { (e.to, e.from) };
                    if a == x && b != i && !seen.contains(&b) {
                        seen.push(b);
                        stack.push(b);
                    }
                }
            }
            seen.sort_unstable();
            seen
        };
        (walk(false), walk(true))
    }

    fn node(&mut self, id: &str) -> usize {
        if let Some(i) = self.index(id) {
            return i;
        }
        self.nodes.push(Node { id: id.to_string(), label: humanize(id), kind: Kind::Generic, brand: None, facts: vec![], zone: None });
        self.nodes.len() - 1
    }
}

/// "bronze-s3" → "Bronze S3", "api" → "API", "gold-dbt" → "Gold dbt": the label of a
/// component that has none.
fn humanize(id: &str) -> String {
    id.split(['-', '_', '.', '/'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let lw = w.to_lowercase();
            if let Some(b) = BRANDS.iter().find(|b| b.keys.contains(&lw.as_str()) && b.name.to_lowercase() == lw) {
                return b.name.to_string();
            }
            if w.chars().count() <= 3 {
                return w.to_uppercase();
            }
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().chain(c).collect(),
                None => String::new(),
            }
        })
        .collect::<Vec<String>>()
        .join(" ")
}

fn valid_id(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | '/'))
}

fn strip_comment(line: &str) -> &str {
    let b = line.as_bytes();
    for i in 1..b.len() {
        if b[i] == b'#' && b[i - 1].is_ascii_whitespace() {
            return &line[..i];
        }
    }
    line
}

fn list(s: &str) -> Vec<String> {
    s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}

fn parse_facts(body: &str) -> Vec<(String, String)> {
    body.split(',')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| match p.split_once(':') {
            Some((k, v)) => (k.trim().to_ascii_lowercase(), v.trim().to_string()),
            None => (p.to_ascii_lowercase(), String::new()),
        })
        .collect()
}

/// The product a component is, from the words of its id and label.
pub fn brand_of(id: &str, label: &str) -> Option<usize> {
    let text = format!("{id} {label}").to_lowercase();
    let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    BRANDS.iter().position(|b| b.keys.iter().any(|k| words.contains(k)))
}

/// What one line of an `.arch` file says.
#[derive(Clone, Debug, PartialEq)]
enum Line {
    Skip,
    Heading(String),
    Zone(String, Vec<String>),
    /// Steps of a chain and the label of its links.
    Chain(Vec<Vec<String>>, String),
    Decl(String, String, Vec<(String, String)>),
    Bad(String),
}

fn classify(raw: &str) -> Line {
    let t = raw.trim();
    if let Some(h) = t.strip_prefix('#') {
        return Line::Heading(h.trim().to_string());
    }
    let line = strip_comment(t).trim();
    if line.is_empty() {
        return Line::Skip;
    }
    if let Some(rest) = line.strip_prefix('[') {
        let Some((name, members)) = rest.split_once(']') else { return Line::Bad("a zone is `[Name] a, b`".into()) };
        let m = list(members);
        if let Some(bad) = m.iter().find(|x| !valid_id(x)) {
            return Line::Bad(format!("bad id `{bad}`"));
        }
        return Line::Zone(name.trim().to_string(), m);
    }
    let head = line.split_once(':').map(|(h, _)| h).unwrap_or(line);
    if head.contains('>') {
        let (chain, label) = match line.split_once(':') {
            Some((c, l)) => (c, l.trim()),
            None => (line, ""),
        };
        let steps: Vec<Vec<String>> = chain.split("->").flat_map(|p| p.split('>')).map(list).collect();
        if steps.len() < 2 || steps.iter().any(|s| s.is_empty()) {
            return Line::Bad(format!("empty step in `{line}`"));
        }
        if let Some(bad) = steps.iter().flatten().find(|s| !valid_id(s)) {
            return Line::Bad(format!("bad id `{bad}` (letters, digits, - _ . /)"));
        }
        return Line::Chain(steps, label.to_string());
    }
    // declaration: id[: Label] [{facts}]
    let (decl, facts) = match (line.rfind('{'), line.ends_with('}')) {
        (Some(o), true) => (line[..o].trim_end(), parse_facts(&line[o + 1..line.len() - 1])),
        _ => (line, vec![]),
    };
    let (id, label) = match decl.split_once(':') {
        Some((i, l)) => (i.trim(), l.trim()),
        None => (decl.trim(), ""),
    };
    if !valid_id(id) {
        return Line::Bad(format!("bad id `{id}` (letters, digits, - _ . /)"));
    }
    Line::Decl(id.to_string(), label.to_string(), facts)
}

/// The links a chain makes, in order.
fn chain_links(steps: &[Vec<String>]) -> Vec<(String, String)> {
    let mut out = vec![];
    for w in steps.windows(2) {
        for f in &w[0] {
            for t in &w[1] {
                if f != t && !out.contains(&(f.clone(), t.clone())) {
                    out.push((f.clone(), t.clone()));
                }
            }
        }
    }
    out
}

pub fn parse(text: &str) -> Arch {
    let mut a = Arch::default();
    for (no, raw) in text.lines().enumerate() {
        let no = no + 1;
        match classify(raw) {
            Line::Skip => {}
            Line::Heading(h) => {
                if a.title.is_empty() && a.nodes.is_empty() {
                    a.title = h;
                }
            }
            Line::Bad(e) => a.errors.push(format!("line {no}: {e}")),
            Line::Zone(name, members) => {
                let z = a.zones.len();
                a.zones.push(Zone { name, members: vec![] });
                for m in members {
                    let i = a.node(&m);
                    if a.nodes[i].zone.is_none() {
                        a.nodes[i].zone = Some(z);
                        a.zones[z].members.push(i);
                    }
                }
            }
            Line::Chain(steps, label) => {
                for s in steps.iter().flatten() {
                    a.node(s);
                }
                for (f, t) in chain_links(&steps) {
                    let (f, t) = (a.node(&f), a.node(&t));
                    match a.edges.iter_mut().find(|e| e.from == f && e.to == t) {
                        Some(e) if !label.is_empty() => e.label = label.clone(),
                        Some(_) => {}
                        None => a.edges.push(Edge { from: f, to: t, label: label.clone() }),
                    }
                }
            }
            Line::Decl(id, label, facts) => {
                let i = a.node(&id);
                if !label.is_empty() {
                    a.nodes[i].label = label;
                }
                for (k, v) in facts {
                    match a.nodes[i].facts.iter_mut().find(|(x, _)| *x == k) {
                        Some(f) => f.1 = v,
                        None => a.nodes[i].facts.push((k, v)),
                    }
                }
            }
        }
    }
    for n in &mut a.nodes {
        n.brand = brand_of(&n.id, &n.label);
        n.kind = n
            .fact("kind")
            .and_then(Kind::from_name)
            .or_else(|| n.brand().map(|b| b.kind))
            .unwrap_or_else(|| Kind::guess(&n.label, &n.id, Shape::Rect));
    }
    a
}

/// A change made on the canvas, applied to the file's text so the agent's lines stay as written:
/// only the lines it concerns are rewritten.
#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    AddLink(String, String),
    RemoveLink(String, String),
    /// Set a link's label (empty: none).
    LabelLink(String, String, String),
    /// Declare a component, or replace its declaration: one `id: Label {facts}` line.
    Declare(String),
    Remove(String),
    Rename(String, String),
}

impl Edit {
    /// One line for the agent, delivered with the user's next prompt.
    pub fn describe(&self) -> String {
        match self {
            Edit::AddLink(a, b) => format!("+ link {a} > {b}"),
            Edit::RemoveLink(a, b) => format!("- link {a} > {b}"),
            Edit::LabelLink(a, b, l) if l.is_empty() => format!("~ link {a} > {b} (no label)"),
            Edit::LabelLink(a, b, l) => format!("~ link {a} > {b}: {l}"),
            Edit::Declare(line) => format!("= {line}"),
            Edit::Remove(id) => format!("- component {id}"),
            Edit::Rename(a, b) => format!("~ rename {a} → {b}"),
        }
    }
}

fn chain_text(steps: &[Vec<String>], label: &str) -> String {
    let c = steps.iter().map(|s| s.join(", ")).collect::<Vec<_>>().join(" > ");
    if label.is_empty() { c } else { format!("{c}: {label}") }
}

/// The declaration line of a component: only what its id doesn't already say.
pub fn decl_line(n: &Node) -> String {
    let mut s = n.id.clone();
    if n.label != humanize(&n.id) {
        s.push_str(&format!(": {}", n.label));
    }
    if !n.facts.is_empty() {
        let f: Vec<String> = n.facts.iter().map(|(k, v)| if v.is_empty() { k.clone() } else { format!("{k}: {v}") }).collect();
        s.push_str(&format!(" {{{}}}", f.join(", ")));
    }
    s
}

/// Chains without the steps `drop` says go, split where a step empties.
fn split_chain(steps: &[Vec<String>], keep: impl Fn(&str) -> bool) -> Vec<Vec<Vec<String>>> {
    let mut out = vec![];
    let mut cur: Vec<Vec<String>> = vec![];
    for s in steps {
        let s: Vec<String> = s.iter().filter(|x| keep(x)).cloned().collect();
        if s.is_empty() {
            if cur.len() >= 2 {
                out.push(std::mem::take(&mut cur));
            }
            cur.clear();
        } else {
            cur.push(s);
        }
    }
    if cur.len() >= 2 {
        out.push(cur);
    }
    out
}

fn ends_with_newline(text: &str) -> bool {
    text.is_empty() || text.ends_with('\n')
}

fn append(text: &str, line: &str) -> String {
    format!("{text}{}{line}\n", if ends_with_newline(text) { "" } else { "\n" })
}

/// Apply an edit; Err says why it does nothing.
pub fn apply(text: &str, e: &Edit) -> Result<String, String> {
    let a = parse(text);
    let has = |id: &str| a.index(id).is_some();
    let linked = |x: &str, y: &str| match (a.index(x), a.index(y)) {
        (Some(i), Some(j)) => a.edges.iter().any(|e| e.from == i && e.to == j),
        _ => false,
    };
    let lines: Vec<&str> = text.lines().collect();
    let rebuild = |f: &dyn Fn(&str, Line) -> Option<Vec<String>>| -> String {
        let mut out = String::new();
        for raw in &lines {
            match f(raw, classify(raw)) {
                None => {
                    out.push_str(raw);
                    out.push('\n');
                }
                Some(new) => {
                    for l in new {
                        out.push_str(&l);
                        out.push('\n');
                    }
                }
            }
        }
        if !ends_with_newline(text) && out.ends_with('\n') && !lines.is_empty() {
            out.pop();
        }
        out
    };
    match e {
        Edit::AddLink(x, y) => {
            if x == y || !valid_id(x) || !valid_id(y) {
                return Err("a link joins two different components".into());
            }
            if linked(x, y) {
                return Err(format!("{x} already feeds {y}"));
            }
            Ok(append(text, &format!("{x} > {y}")))
        }
        Edit::RemoveLink(x, y) => {
            if !linked(x, y) {
                return Err(format!("{x} doesn't feed {y}"));
            }
            Ok(rebuild(&|_, l| match l {
                Line::Chain(steps, label) if chain_links(&steps).iter().any(|(f, t)| f == x && t == y) => {
                    // a hop between single steps splits the chain there; otherwise one line per link left
                    let hop = steps.windows(2).position(|w| w[0] == [x.clone()] && w[1] == [y.clone()]);
                    let parts: Vec<String> = match hop {
                        Some(i) => [&steps[..=i], &steps[i + 1..]].iter().filter(|p| p.len() >= 2).map(|p| chain_text(p, &label)).collect(),
                        None => chain_links(&steps)
                            .into_iter()
                            .filter(|(f, t)| !(f == x && t == y))
                            .map(|(f, t)| chain_text(&[vec![f], vec![t]], &label))
                            .collect(),
                    };
                    Some(parts)
                }
                _ => None,
            }))
        }
        Edit::LabelLink(x, y, label) => {
            if !linked(x, y) {
                return Err(format!("{x} doesn't feed {y}"));
            }
            let single = |steps: &[Vec<String>]| steps.len() == 2 && steps[0] == [x.clone()] && steps[1] == [y.clone()];
            let own_line = lines.iter().any(|r| matches!(classify(r), Line::Chain(s, _) if single(&s)));
            if own_line {
                return Ok(rebuild(&|_, l| match l {
                    Line::Chain(steps, _) if single(&steps) => Some(vec![chain_text(&steps, label)]),
                    _ => None,
                }));
            }
            let without = apply(text, &Edit::RemoveLink(x.clone(), y.clone()))?;
            Ok(append(&without, &chain_text(&[vec![x.clone()], vec![y.clone()]], label)))
        }
        Edit::Declare(line) => {
            let Line::Decl(id, _, _) = classify(line) else { return Err(format!("not a declaration: `{line}` (id: Label {{facts}})")) };
            let out = rebuild(&|_, l| match l {
                Line::Decl(d, _, _) if d == id => Some(vec![]),
                _ => None,
            });
            // keep the declaration where the first one was
            let first = lines.iter().position(|r| matches!(classify(r), Line::Decl(d, _, _) if d == id));
            if let Some(i) = first {
                let mut v: Vec<String> = out.lines().map(String::from).collect();
                v.insert(i.min(v.len()), line.trim().to_string());
                let mut s = v.join("\n");
                if ends_with_newline(text) {
                    s.push('\n');
                }
                return Ok(s);
            }
            Ok(append(text, line.trim()))
        }
        Edit::Remove(id) => {
            if !has(id) {
                return Err(format!("no component {id}"));
            }
            Ok(rebuild(&|_, l| match l {
                Line::Decl(d, _, _) if d == *id => Some(vec![]),
                Line::Zone(name, m) if m.contains(id) => {
                    let m: Vec<String> = m.into_iter().filter(|x| x != id).collect();
                    Some(if m.is_empty() { vec![] } else { vec![format!("[{name}] {}", m.join(", "))] })
                }
                Line::Chain(steps, label) if steps.iter().flatten().any(|s| s == id) => {
                    Some(split_chain(&steps, |s| s != id).iter().map(|c| chain_text(c, &label)).collect())
                }
                _ => None,
            }))
        }
        Edit::Rename(old, new) => {
            if !has(old) {
                return Err(format!("no component {old}"));
            }
            if has(new) || !valid_id(new) {
                return Err(format!("`{new}` is taken or not a valid id"));
            }
            let map = |s: &String| if s == old { new.clone() } else { s.clone() };
            Ok(rebuild(&|raw, l| match l {
                Line::Decl(d, _, _) if d == *old => {
                    let t = raw.trim_start();
                    Some(vec![format!("{}{new}{}", &raw[..raw.len() - t.len()], &t[old.len()..])])
                }
                Line::Zone(name, m) if m.contains(old) => Some(vec![format!("[{name}] {}", m.iter().map(map).collect::<Vec<_>>().join(", "))]),
                Line::Chain(steps, label) if steps.iter().flatten().any(|s| s == old) => {
                    let s: Vec<Vec<String>> = steps.iter().map(|st| st.iter().map(map).collect()).collect();
                    Some(vec![chain_text(&s, &label)])
                }
                _ => None,
            }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAKEHOUSE: &str = "# Medallion Lakehouse
orders: Orders API {rate: 45MB/s}
oltp: OLTP DB (CDC) {rate: 35MB/s}
silver: Silver Spark {cap: 65MB/s, cost: 2.5€/h}

orders, oltp > kafka > bronze-s3 > silver > gold-dbt > fanout > bi, api
orders > kafka: JSON
";

    #[test]
    fn lakehouse() {
        let a = parse(LAKEHOUSE);
        assert!(a.errors.is_empty(), "{:?}", a.errors);
        assert_eq!(a.title, "Medallion Lakehouse");
        assert_eq!(a.nodes.len(), 9);
        assert_eq!(a.edges.len(), 8);
        let id = |s: &str| a.index(s).unwrap();
        let brand = |s: &str| a.nodes[id(s)].brand().map(|b| b.name);
        assert_eq!(brand("kafka"), Some("Kafka"));
        assert_eq!(brand("bronze-s3"), Some("S3"));
        assert_eq!(brand("silver"), Some("Spark"));
        assert_eq!(brand("gold-dbt"), Some("dbt"));
        assert_eq!(brand("oltp"), Some("PostgreSQL"));
        assert_eq!(a.nodes[id("kafka")].kind, Kind::Queue);
        assert!(a.nodes[id("kafka")].brand().unwrap().svg.unwrap().contains("<path d="));
        assert!(a.nodes[id("bronze-s3")].brand().unwrap().svg.is_none());
        assert_eq!(a.nodes[id("bronze-s3")].label, "Bronze S3");
        assert_eq!(a.nodes[id("gold-dbt")].label, "Gold dbt");
        assert_eq!(a.nodes[id("api")].label, "API");
        assert_eq!(a.nodes[id("fanout")].label, "Fanout");
        assert_eq!(a.nodes[id("silver")].fact("cost"), Some("2.5€/h"));
        assert_eq!(a.edges.iter().find(|e| e.from == id("orders")).unwrap().label, "JSON");
        assert_eq!(a.role(id("orders")), Role::Source);
        assert_eq!(a.role(id("bi")), Role::Sink);
        assert_eq!(a.role(id("silver")), Role::Step);
        let (up, down) = a.related(id("silver"));
        assert_eq!(up.len(), 4);
        assert_eq!(down.len(), 4);
    }

    #[test]
    fn zones_overrides_and_errors() {
        let a = parse("[Ingest] api, q # the edge\nq {kind: db, late}\napi > q > \nbad id: x\nx > x");
        let q = a.index("q").unwrap();
        assert_eq!(a.zones[0].members.len(), 2);
        assert_eq!(a.nodes[q].kind, Kind::Db);
        assert_eq!(a.nodes[q].fact("late"), Some(""));
        assert_eq!(a.errors.len(), 2, "{:?}", a.errors);
        assert!(a.edges.is_empty());
        assert_eq!(a.title, "");
    }

    #[test]
    fn edits_touch_only_their_lines() {
        let src = "# T\norders: Orders API {rate: 45MB/s}\n# keep me\norders, oltp > kafka > s3 > silver: Parquet\n[Ing] orders, kafka\n";
        let ok = |e: Edit| apply(src, &e).unwrap();

        let t = ok(Edit::AddLink("silver".into(), "bi".into()));
        assert_eq!(t, format!("{src}silver > bi\n"));
        assert!(apply(src, &Edit::AddLink("kafka".into(), "s3".into())).is_err());

        let t = ok(Edit::RemoveLink("kafka".into(), "s3".into()));
        assert!(t.contains("orders, oltp > kafka: Parquet\ns3 > silver: Parquet\n"), "{t}");
        assert!(t.contains("# keep me\n"));
        let t = ok(Edit::RemoveLink("oltp".into(), "kafka".into()));
        assert!(t.contains("orders > kafka: Parquet\nkafka > s3: Parquet\ns3 > silver: Parquet\n"), "{t}");
        assert_eq!(parse(&t).edges.len(), 3);

        let t = ok(Edit::Remove("kafka".into()));
        assert!(t.contains("s3 > silver: Parquet\n[Ing] orders\n"), "{t}");
        assert!(!t.contains("orders, oltp >"));
        let t = ok(Edit::Remove("orders".into()));
        assert!(t.starts_with("# T\n# keep me\noltp > kafka > s3 > silver: Parquet\n[Ing] kafka\n"), "{t}");

        let t = ok(Edit::Declare("orders: Orders {rate: 50MB/s}".into()));
        assert!(t.starts_with("# T\norders: Orders {rate: 50MB/s}\n# keep me"), "{t}");
        let t = ok(Edit::Declare("cache: Redis".into()));
        assert!(t.ends_with("[Ing] orders, kafka\ncache: Redis\n"));
        assert!(apply(src, &Edit::Declare("a > b".into())).is_err());

        let t = ok(Edit::Rename("kafka".into(), "bus".into()));
        assert!(t.contains("orders, oltp > bus > s3 > silver: Parquet\n[Ing] orders, bus\n"), "{t}");
        assert!(apply(src, &Edit::Rename("kafka".into(), "s3".into())).is_err());

        let t = ok(Edit::LabelLink("kafka".into(), "s3".into(), "Avro".into()));
        let a = parse(&t);
        let (k, s3) = (a.index("kafka").unwrap(), a.index("s3").unwrap());
        assert_eq!(a.edges.iter().find(|e| e.from == k && e.to == s3).unwrap().label, "Avro");
        assert_eq!(a.edges.len(), 4);
        let t2 = apply(&t, &Edit::LabelLink("kafka".into(), "s3".into(), "JSON".into())).unwrap();
        assert!(t2.ends_with("kafka > s3: JSON\n"), "{t2}");

        let n = &parse(src).nodes[0];
        assert_eq!(decl_line(n), "orders: Orders API {rate: 45MB/s}");
        assert_eq!(Edit::RemoveLink("a".into(), "b".into()).describe(), "- link a > b");
    }
}
