# `.arch` — architecture cards with data flowing

For a system or data platform drawn as components (sources, queues, jobs, stores, serving).
One line each; write only what the defaults don't already say.

```
# Medallion Lakehouse
orders: Orders API {rate: 45MB/s}
silver: Silver Spark {cap: 65MB/s, cost: 2.5€/h}
[Ingestion] orders, oltp, kafka
orders, oltp > kafka > bronze-s3 > silver > gold-dbt > bi, api
orders > kafka: JSON
```

- First `#` line: title. `a, b > c > d` links each step to the next; `: JSON` labels them all.
- `id: Label {facts}` only when the label or facts add something: an id alone gets a label
  (`bronze-s3` → "Bronze S3") and its product and kind from its words (kafka, s3, spark, dbt,
  postgres/oltp, bigquery, clickhouse, airflow, redis, superset…). `{kind: queue}` overrides.
- `[Zone] a, b` groups components. Facts are shown as written: up to 4 per card, only ones you
  read from code, config or metrics, never guessed.

The user edits `.arch` screens on the canvas (move, link, add, edit, delete); the file already
holds their changes. `<name>.arch: + link a > b`, `- component x`, `= id: Label {…}`, `~ rename a → b`
lines in a prompt report them: re-read the file before rewriting it, and keep their edits.
