---
name: canvas
description: TRIGGER when an answer needs a picture the terminal can't draw — a system or data-platform architecture, a process flow / DAG, data lineage (tables, notebooks, jobs, column-level), a database schema / ERD, review findings tied to file:line, row counts through a SQL refactor or pipeline, or a document to mark up — and when starting or progressing a multi-step objective on the board. Write it as a canvas screen that CC Deck renders natively, instead of ASCII art or a long structured wall of text. DO NOT TRIGGER for questions (use your input tool), shareable deliverables, or anything that fits in a few lines of prose.
---

# Canvas

The SessionStart hook prints `canvas ready … session dir <dir>; write screens to <dir>/content/`.
CC Deck (Canvas page) shows each file you write there and reloads it when you rewrite it.
Write the **leanest file that carries the idea**; check one with `claude-deck canvas check <file>`.

## How much to draw

**One screen per answer**, only when the terminal can't show it: a shape, a quantity, or a list
the user acts on. Fits in a few lines → no screen. A decision → your input tool, not a screen.
Never draw one idea twice. After writing, say in one line what is on the canvas, then 2–4 sentences.

| Screen | For | Format | Before writing, read |
|---|---|---|---|
| `.arch` | the architecture of a system or data platform: components (sources, queues, jobs, stores, BI) and what flows between them | `a, b > c: JSON`, `id: Label {rate: 45MB/s}` | `ref/arch.md` |
| `.mmd` | a process flow, request path, DAG, code-level structure | Mermaid `flowchart` / `sequenceDiagram` | `ref/flow.md` (extensions: named flows, kinds, collapse) |
| `.lineage` | data lineage: tables, notebooks, jobs, columns | `a, b > job > c`, `t.col < s.col` | `ref/lineage.md` |
| `.dbml` | a database schema / ERD | DBML (dbdiagram.io) | `ref/dbml.md` |
| `.rv` / `.rows` | findings to keep or skip / row counts through a refactor | `key: file:line \| sev \| what \| fix` | `ref/review.md` |
| `.doc` / `.open` / `.atlas` | a Markdown file to comment on / a file to show / a codebase map | one absolute path | — |
| `.plan` | a work breakdown to push to Jira | | the jira skill |

`ref/` is next to this file. Read only the one you need, once per session.

## Code structure

`claude-deck atlas callers NAME` / `callees NAME` / `find NAME` / `atlas` (summary), or the MCP tools
`atlas_*`, answer "who calls this, where is it defined" — cheaper than reading files to find out.
A `.atlas` screen (one line: folder path) lets the user explore the code: modules → files → symbols,
who wrote what and why, plain-words explanations.

## Objectives board

For several steps or a named larger goal: `claude-deck canvas objectives`, then read `ref/board.md`.
`board:<slug>: …` lines in a prompt are the user's edits: follow them, re-read the file first.

## Rules

- New file per screen with a semantic name; reuse a name only to update that view.
- `.html` is a last resort: it opens in a browser, not in CC Deck.
