# Validity dates and "contradicts" links

Items can say when they hold, and which other items they pull against.
A check flags items past their last valid day; it never deletes anything.
Overlap's conflicting rules can be turned into "contradicts" links, as a proposal a person accepts.
This is Stage L item L7.4 ([plan 18 §5.5](../plan/18-workspace-layers.md#55-the-growth-loop), D237, D61).
The code is `sy_model::validity`, `sy_overlap::contradicts` and the `validity.*` checks in `sy-check`.

## Validity dates

| Field | Means | Form |
|---|---|---|
| `valid_from` | The first day the item holds | `YYYY-MM-DD` |
| `valid_until` | The last day the item holds | `YYYY-MM-DD` |

- **Both are optional.** An item with no dates always holds.
- **Notes and rules** carry them at the top of their frontmatter (`note.schema.json`). `valid-from` and `valid-until` are read too, as `as-of` already is.
- **Skills** carry them in `metadata` (`skill.schema.json`), because the Agent Skills spec allows only text values there and no extra top-level fields.
- **The last day still holds.** An item is expired from the day after `valid_until`.
- **Existing fields keep their jobs.** `as_of` says when the content was last true, which drives freshness. `superseded_by` names what replaced an archived item. Validity dates say when the item applies.

### Where an item stands

`Validity::status(today)` gives one of three answers:

| Status | When |
|---|---|
| `not-yet` | Today is before `valid_from` |
| `current` | Otherwise, including items with no dates |
| `expired` | Today is after `valid_until` |

### The checks

| Id | What it flags | Severity |
|---|---|---|
| `validity.expired` | A live item past its `valid_until` | warning (`stale`) |
| `validity.range` | A date that isn't a real date, or a `valid_until` before the `valid_from` | warning (`frontmatter`) |

- Archived files and templates are skipped.
- The fix is a person's choice: move `valid_until` later if the item still holds, or retire it.

### Retiring an item, with nothing lost

A newer rule retires an older one with provenance (plan 18 §5.5):

1. The older one gets its `valid_until`.
2. It moves to `_archive/` with `superseded_by` naming the newer one (`lifecycle.superseded` checks this).
3. The newer one says `refutes` the older one in its `relations`.

Each step is a proposal through the writer. L7.1 (propose, apply, archive) owns the flow.
It runs when the newer item's change holds its trial: [growth-loop.md](../stage-l/growth-loop.md).

## "Contradicts" links

`contradicts` is one of the model's own typed relations (D61): two items pull against each other, and both still hold.
It sits in a note's or rule's frontmatter, under `relations`, as one target or a list:

```yaml
relations:
  contradicts:
    - "[[rules/history]]"
    - team-handbook:rules/merging.md
```

- **A workspace file** is named by a wikilink: its path without `.md`. Other extensions stay, such as Cursor's `.mdc`.
- **An item in another connected source** is named `<source id>:<item key>`, since a wikilink can't reach outside the workspace. The link checks don't read this form as a wikilink.
- The index reads each target as a `contradicts` edge (`relations.contradicts`).

### From conflicting rules to a link

Overlap marks two rules as `conflicting-rules` when one says do where the other says don't ([overlap.md](overlap.md#conflicting-rules)).
The record now keeps both lines in `contradicts.lines`, first-ranked member first.

`sy_overlap::contradicts::propose(root, workspace, overlap)` turns such a cluster into one proposal:

- **Each rule in the workspace** gets a `contradicts` link to every other rule in the cluster.
- **Rules in other sources are never written.** They are read-only; the link lives on the workspace side, and a note says so.
- **Existing targets stay,** in their order. New ones go after them.
- **A rule already linked** gives no change, so asking twice proposes nothing.
- **A rule file with no frontmatter** gets a new block at the top holding only the link. The review shows it.
- **Only conflicting-rules clusters** can be linked. A duplicate cluster is refused.

When the proposal is saved, its change-effect id goes in `contradicts.proposal`. `carry` keeps it across runs, as it keeps the cluster's own state.

## What SY-31 needs (item detail)

The screen shows an item's validity and its contradicts links. The engine gives it:

- `Validity::of(frontmatter)`: `from`, `until` and `superseded_by`, or the problem in plain words.
- `Validity::status(today)`: `not-yet`, `current` or `expired`, for the badge.
- `validity::contradicts(frontmatter)`: each target without its brackets. A target with a `:` names an item in another source.
- The `validity.*` issues for that file, from the checks.

Not built here: a service call that returns these for one item, the TypeScript types, and the screen itself. Those belong to the item that builds SY-31.
Built by L3.10: `workspace_item` returns them as `ItemValidity` and `Contradiction` ([workspace-place.md](../stage-l/workspace-place.md)).
