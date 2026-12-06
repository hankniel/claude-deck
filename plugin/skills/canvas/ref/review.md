# `.rv`, `.rows`, `.doc`

```
? Review: incremental refactor of stg_events
1: models/staging/stg_events.sql:42 | high | dedup keeps the first row | use argMax(value, ingested_at)
```

The user keeps findings and sends; **fix only the kept ones**. Wait with
`claude-deck canvas wait <session dir> <name>.rv 540` (Bash timeout 600000) or take the answer
from the next prompt. `.rows` lines come from counts you actually ran (`? title` first).
`.doc` comments arrive as `¶3: …`.
