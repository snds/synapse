# Combine

Combine turns an overlap into one item that takes the best of each copy.
An agent writes the draft through chat; Synapse checks it and makes it one proposal.
Nothing is written until a person accepts it, and undo is exact.
This is Stage L item L2.8 ([plan 18 §4.4](../plan/18-workspace-layers.md#44-overlap-the-feature-sources-is-known-for), threat T3: a wrong merge loses a skill's nuance).
The engine is `sy_overlap::combine`; the service's half is `sy_service::combine`.

## The flow

1. **The person presses Combine on an overlap** (SY-24). The chat opens, scoped to that cluster: `useChat().combine(overlap)` in the app.
2. **The service starts a run** (`overlap_combine_start {id, overlap, target?, prompt?}`). It reads every member's text: the workspace's from its files, another source's through its connector into a scratch folder. Each text is fenced as data with the `read` tool's bounds (LS1), numbered in the cluster's ranked order. The run goes through the agent bridge on the person's account.
3. **The agent replies with a draft and its quotes**, in this shape:

   ```
   <draft>
   the whole new file, frontmatter included
   </draft>
   <took from="1">
   a passage copied word for word from item 1
   </took>
   ```

4. **The service checks the draft and saves one proposal** (`overlap_combine_finish {run}`).

## The checks (T3)

A draft is refused, and nothing is saved, when:

- a quoted passage isn't word for word in the item it names;
- a quoted passage isn't in the draft;
- fewer than two items are quoted (that isn't a combine);
- the draft holds the `<item-data>` bounds, or its frontmatter doesn't read, or it is over 60,000 bytes;
- a member changed while the agent worked, so its quotes may be out of date.

Quotes are compared with runs of white space as one space.
Hidden characters, and the `[U+200B]` marks the bounds show them as, are left out of the comparison.

A draft that passes is shown two ways:

- **Each line with where it came from.** A line inside a quote names its item. A line no quote covers is the agent's own words.
- **What each item lost.** Its meaningful lines that nothing in the draft lines up with (the same line matching as overlap's `body-diff`), up to 20 each.

## The proposal

One proposal, with two files:

| File | Change |
|---|---|
| The combined item | Added. A skill goes in a folder beside the first item, named `<first>-combined` (then `-combined-2`, …). A Markdown item goes beside it the same way. The caller can name another place. |
| `sources.lock` | Every member switched off by its own item switch ([switches.md](switches.md)), and a lock entry for the new item. |

The lock entry:

- `item`: the workspace's own source and the new key; `mode` is `copy`; `path` is the key.
- `combined_from`: every member, in ranked order.
- `hash`: the new item's content hash, as `content_hash` gives once it is written.
- `version`: the overlap's id. A combined item has no source commit, and the schema needs a commit or a version.
- `licence`: the members' licences from their lock entries, joined with `AND`. The workspace's own items carry none. A member from another source with no entry, or a combine of only the workspace's own items, gives `NOASSERTION`.

The proposal's reason names each source and the passages taken from it.
It is saved with Synapse's fence, review context and a `combine` evaluator record naming the agent app that drafted it ([proposals.md](../stage-l/proposals.md)). The record's test is `none`: whether the new item does the old ones' job is the owner's call.
Undo removes the new file and puts the lock's old bytes back.
The cluster's record comes back with `state: proposed` and the proposal's id (`combine::mark`).

## Contradicting rules

A conflicting-rules cluster is never combined: a merge would hide the clash.
Keep the first, or change one of the rules ([overlap.md](overlap.md#conflicting-rules)).

## In the app

- `app/src/lib/combine.ts`: the cluster's chat scope (one thread per cluster), and the draft as SY-24 shows it.
- The chat panel: an overlap's thread starts with "Draft the combined item". When the run ends, the card shows the proposal, the draft as a diff (lines from the first item as context, others added with `# from <source>`, the first item's dropped lines removed), and what each source kept and lost. "Review draft" opens the proposal.
- The scope holds until the address changes.

## What later items build on

- **L2.9, the Overlaps screen,** places the Combine action on a cluster: `useChat().combine(overlap)` with the record `detect` made. It stores the returned record, so `carry` keeps the cluster proposed.
- **The review itself** is the proposal review (SY-04, L1.5).
