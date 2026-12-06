# Objectives board

Long-lived objectives with tasks, plus each session's live state. A session works on at most one.

- Several steps, or part of a named larger goal: `claude-deck canvas objectives`, reuse a matching
  slug, else ask before `claude-deck canvas attach <session dir> <slug> "Title"` (prints the file).
- Edit that file: `- [ ]` todo, `- [~]` doing, `- [x]` done (verified, not just written),
  `- [!]` blocked, `  > note` under a task. Tasks are outcomes, not tool calls.
- `board:<slug>: …` lines in a prompt are the user's edits: follow them, re-read the file first.
