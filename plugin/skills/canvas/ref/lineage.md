# `.lineage` — Databricks-style lineage

One line each; names are three-part (`catalog.schema.table`) or paths. Any name used only in an
edge is a table. Kinds: `table view mv streaming notebook job pipeline dashboard query model volume
file external`. Columns are optional (`name` or `name:type`).

```
title: Orders
focus: main.silver.orders
main.bronze.orders   table     id, amount:decimal, ts
etl/clean_orders     notebook
kafka.orders         external
kafka.orders > main.bronze.orders
main.bronze.orders, main.bronze.fx > etl/clean_orders > main.silver.orders > revenue_dash
main.silver.orders.amount_usd < main.bronze.orders.amount, main.bronze.fx.rate
```

`a, b > c > d` are edges (`->` works too); `target.col < source.col, …` is column lineage (it also
links the tables). Only edges read from code or catalog lineage, never guessed.

Facts you actually read can follow a declaration: `{rows: 48.2M, fresh: 5m, late}`.
