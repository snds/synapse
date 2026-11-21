# The clean-up scan

The clean-up scan finds what to tidy in a workspace, after an import or any time.
Each finding names its rule and carries one proposal.
Nothing is deleted, and nothing is written until a person applies a proposal.
Undo puts every byte back.

This is Stage L item L6.10 ([plan 18 §7.4](../plan/18-workspace-layers.md#74-importing-an-experienced-users-workspace); D264; journeys J6 and J7; screen SY-53).

The rules are `sy_check::cleanup`. The import's pieces (where the layout map puts an item, git's history, settling unsure items) are `sy_plan::cleanup`. The service's methods are `cleanup_*`. On the command line it is `sy cleanup <workspace>`, read only.

## The rules

| Rule | Finds | Proposal |
|---|---|---|
| `cleanup.duplicate` | Exact copies: the same bytes in two places | Archive the copy, with `superseded_by` naming the one kept |
| `cleanup.duplicate` | Items that do the same job (L2.7's overlap detector) | Combine them through chat (L2.8) |
| `cleanup.stale` | Items past `valid_until`, with `superseded_by`, or `status: deprecated` (L7.4) | Archive |
| `cleanup.stale` | Copies behind their source (L2.5's drift audit) | Keep or put back, in Sources |
| `cleanup.orphan` | Items nothing links to, that no agent app loaded in 90 days, and that git shows unchanged in 90 days | Archive |
| `cleanup.misplaced` | Items the layout map puts in another folder (a skill filed with notes; a frontmatter `type` that differs from the folder) | Move, as a course correction (L3.7) |
| `cleanup.baton` | Batons over 12 KB whose older history can move out | The `batons.size` fix: history to `history/YYYY-MM.md` |
| `cleanup.broken-link` | `[[links]]` whose target isn't there | Point it at the one file with that name, or keep its words without the brackets |

The copy that stays is the one used most: named at session start, then loaded, then linked, then the shorter path.

Inside one workspace, short notes often share links and headings.
So two items count as doing the same job only when their name, triggers or description agree as well.

## Safe to remove, in one step

An archive finding is ticked by default.
Everything ticked is archived in one proposal, applied when the person presses "Archive N items".
Each item moves to the archive folder with `valid_until` and a line in `ARCHIVE-LOG.md`.
The person isn't asked about each item (D264).

A finding is **held back** when archiving it could seriously damage the workspace:

- a file agent apps read at session start names it;
- a baton links to it;
- an agent app loaded it within 90 days;
- the route log is too short, or missing, to show it isn't loaded.

A held-back item is listed with why. It is never in the one step.
**Keep** takes an item out of the step and remembers it (`cleanup/kept.json` in the app's data folder).

A move, a baton, a link or a combine is its own proposal, saved for review.
Moves, batons and links are course corrections, so each carries its notice (L3.7).

**The baton fix writes in a project folder ([D276](../plan/decisions.md#d276)).** It is the only clean-up change that may.
Every other proposal carries the app's own fence, which refuses any path in a project folder (security review LS7).
The baton fix carries a baton fence instead.
That fence lets through only the project's `SESSION-STATE.md`, its `history/YYYY-MM.md` month files and its `history/README.md` index.
It lets them through only when the text moves word for word: nothing lost, the standing fields the same, and no new words except the fix's own fixed lines (`sy_write::baton_fix::moves_only`, D100's guard plus that last check).
The writer checks it at save and again at apply.
Any other file in the project is still refused, even when it is in the same proposal as the fix.
Archives carry an evaluator record with origin `grow`, like the growth loop's archive step (L7.1).

## Settling an import's unsure items

L6.9 leaves an item unsure when its evidence is mixed or missing.
With an import's id, `cleanup_scan` scans the holding area too.
It suggests "dead" for each unsure item that is an exact copy, retired by its own frontmatter, or used by nothing.
It never suggests "dead" for an item an agent app loaded within the window.
The person confirms each one ("Mark dead", which is `holding_overrule`).

Without a route log, an orphan needs git to show it unchanged in 90 days.
That is how the scan helps with the "unsure" items a dry run on a workspace with no route log finds.

## The screen (SY-53)

Checks › Clean-up. The result leads in large type: how many items are safe to remove, and what that frees (kilobytes, and a skill's name and description at every session start).
One primary button archives them. Undo is promised beside it.
The groups follow, each with its reason and a box.
The open group lists its items, each with Keep or its own action, and held-back items below.
The import's suggestions come last.

## Not settled here

- **Session-start tokens** count a skill's name and description only. Rules and contract files that load whole are never archived without a person, so they aren't counted.
- **Kept items** are kept by path on this device only.
- **The owner's workspace** wasn't scanned while building this. Run `sy cleanup ~/Projects/Workspace` to see what it finds.
