# `.mmd` — flowcharts

Plain Mermaid `flowchart LR|TB`; **≤ 12 boxes on the first view, labels of a few words**. CC Deck
draws it interactively (collapsible subgraphs, click-to-trace, search, pan/zoom), so a larger graph
is fine **when grouped**: one `subgraph` per layer or system, detail closed.

```
flowchart LR
  %% collapsed: staging
  raw[(events_raw)] --> stg_events
  subgraph staging [Staging]
    stg_events --> stg_sessions
  end
  stg_sessions -->|daily| fct_retention
  click stg_events "models/staging/stg_events.sql:12" "stg_events"
```

`%% collapsed: a, b` (or `*`) starts groups closed; `click id "path[:line]|url" "tip"` opens a file
or URL. For an architecture, `%% flow Checkout: web > api > orders, orders > db` names a request
path the user can step through (one line per flow, ids of linked nodes). Boxes get an icon from
their words (Postgres, Redis, Kafka, API gateway, worker…) or a class named after the kind
(`x:::db`, `:::cache`, `:::queue`, `:::job`, `:::gateway`, `:::ui`, `:::external`); `-.->` or a label
like "publish …" draws an async link. `sequenceDiagram` is drawn natively too (participants, messages, notes, alt/loop blocks);
other Mermaid types are shown as source only — prefer a flowchart, `.lineage` or `.dbml`.
