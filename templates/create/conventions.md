# Conventions

How things are written in this workspace, so any agent or person finds them where they expect.

## Notes and relations

A note can say how it relates to others in its frontmatter, so the graph knows the kind of link, not only that there is one:

```yaml
relations:
  builds-on:   ["[[the-note-it-extends]]"]
  relates-to:  ["[[a-note-on-the-same-topic]]"]
  refutes:     ["[[a-note-it-replaces]]"]
```

## Memory

One durable fact per file in `06-context/memory/`, listed in `MEMORY.md` with one line each.

## Decisions

One file per decision in `06-context/decisions/`: what was decided, why, and what else was considered.

## Batons

Each project's `SESSION-STATE.md` opens with its Live handoff: focus, working set, last action, next action, open decisions. It holds no permissions; a permission is a dated decision of its own.

## Dates

Dates are written `YYYY-MM-DD`; a time carries its offset (`2026-10-18T14:00:00-07:00`).
