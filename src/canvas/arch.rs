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
    id.split(|c: char| c == '-' || c == '_' || c == '.' || c == '/')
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

pub fn parse(text: &str) -> Arch {
    let mut a = Arch::default();
    for (no, raw) in text.lines().enumerate() {
        let no = no + 1;
        let t = raw.trim();
        if let Some(h) = t.strip_prefix('#') {
            if a.title.is_empty() && a.nodes.is_empty() {
                a.title = h.trim().to_string();
            }
            continue;
        }
        let line = strip_comment(t).trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix('[') {
            let Some((name, members)) = rest.split_once(']') else {
                a.errors.push(format!("line {no}: a zone is `[Name] a, b`"));
                continue;
            };
            let z = a.zones.len();
            a.zones.push(Zone { name: name.trim().to_string(), members: vec![] });
            for m in list(members) {
                if !valid_id(&m) {
                    a.errors.push(format!("line {no}: bad id `{m}`"));
                    continue;
                }
                let i = a.node(&m);
                if a.nodes[i].zone.is_none() {
                    a.nodes[i].zone = Some(z);
                    a.zones[z].members.push(i);
                }
            }
            continue;
        }
        let head = line.split_once(':').map(|(h, _)| h).unwrap_or(line);
        if head.contains('>') {
            let (chain, label) = match line.split_once(':') {
                Some((c, l)) => (c, l.trim()),
                None => (line, ""),
            };
            let steps: Vec<Vec<String>> = chain.split("->").flat_map(|p| p.split('>')).map(list).collect();
            if steps.len() < 2 || steps.iter().any(|s| s.is_empty()) {
                a.errors.push(format!("line {no}: empty step in `{line}`"));
                continue;
            }
            if let Some(bad) = steps.iter().flatten().find(|s| !valid_id(s)) {
                a.errors.push(format!("line {no}: bad id `{bad}` (letters, digits, - _ . /)"));
                continue;
            }
            let ids: Vec<Vec<usize>> = steps.iter().map(|s| s.iter().map(|n| a.node(n)).collect()).collect();
            for w in ids.windows(2) {
                for &f in &w[0] {
                    for &t in &w[1] {
                        if f == t {
                            continue;
                        }
                        match a.edges.iter_mut().find(|e| e.from == f && e.to == t) {
                            Some(e) if !label.is_empty() => e.label = label.to_string(),
                            Some(_) => {}
                            None => a.edges.push(Edge { from: f, to: t, label: label.to_string() }),
                        }
                    }
                }
            }
            continue;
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
            a.errors.push(format!("line {no}: bad id `{id}` (letters, digits, - _ . /)"));
            continue;
        }
        let i = a.node(id);
        if !label.is_empty() {
            a.nodes[i].label = label.to_string();
        }
        for (k, v) in facts {
            match a.nodes[i].facts.iter_mut().find(|(x, _)| *x == k) {
                Some(f) => f.1 = v,
                None => a.nodes[i].facts.push((k, v)),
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
}
