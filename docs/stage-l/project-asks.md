# Owner-only decisions go to asks

Stage L item L3.9, [plan 18 §3.3 and §5.3](../plan/18-workspace-layers.md#53-organising-rules-and-course-corrections), threat T2.

**In short:** when the project checks (L3.6) find something only a project's owner can settle, it becomes an ask on that project.
Synapse works these asks out from the checks each time.
It never writes them into the project's `asks.md`, and it never changes the project.
An ask closes by itself once the check stops finding it.

## Which findings become asks

Every finding in the per-project report ([project-checks.md](project-checks.md)) is routed `ask` or `correction`.

- **Routed `ask`:** it becomes an ask on its project.
- **Routed `correction`:** it's Synapse's to fix with a notice (L3.7), so it never shows here.
- **Settled by the workspace itself:** no ask. That covers a pending migration group (D88), which the migration fixes everywhere at once, and a fix the fix pass makes mechanically (`sy_check::fixes::FIXABLE`), which arrives as a proposal anyway.

A file loose in the projects area belongs to no one project.
Its ask comes with `project: false`, so the app can show it in the Workspace entry (plan 14 §12.3).

## One ask per finding

- An ask's id is `chk-` and 8 hex digits, made from the check and the file it's about.
- So the same finding is the same ask on every run.
- Two issues from one check about the same file make one ask, with every file listed in `refs`. If either goes out live, the ask does.
- The kind is `decide` for conflicting facts (a choice only the owner can make) and `do` for the rest.
- The question is the check's own summary, and `fix` says what would settle it.
- Each ask names the workspace rule it serves (`rule`) and whether it goes out live or in the digest (`delivery`, D267).

## Closing on its own

- Nobody answers a finding's ask. The owner, or an agent working for them, fixes the project.
- On the next look the check no longer finds it, so the ask is gone.
- The service reports the asks that just closed (`closed`), with the day they were first seen and the day they cleared.
- If the finding comes back, it's a new ask from that day.

The only thing kept is the day each open ask was first seen, so its age holds across runs.
It's a small record on this device, beside the saved proposals (`<index>.project-asks.json`), never in the workspace.

## The owner's own file wins

An ask in the project's `asks.md` with the same id stands in for the finding's ask:

- **open:** it's the same ask, so it shows once, from the file;
- **dropped:** the owner set the finding aside, so it stops showing;
- **done or answered** while the check still finds it: the finding's ask shows again, since the fix didn't hold.

Synapse never writes that file for a finding. An owner or agent who wants to discuss one there files it with `sy asks add --id <the ask's id>`.

## For the screens (SY-33)

- **`project_checks`** (service call): every project the checks know, each with
  - `project`: its folder, title, baton and every finding (L3.6's `ProjectCheck`);
  - `asks`: its finding asks, oldest first;
  - `filed`: its own asks file, when it has one;
  - and `closed`: the asks this look closed.
- **`project_work`** now carries `checks`, the project's finding asks. Its checklist order lists each as a `check` row at the end, since it blocks no work item.
- The app has `projectChecksQuery()` in `app/src/lib/engine.ts`, and the types in `app/src/generated` (`ChecksReport`, `ProjectChecks`, `FindingAsk`, `ClosedAsk`).

Built by L3.10 ([workspace-place.md](workspace-place.md)): the `check` row, the `project: false` asks in the Workspace entry, and "Ask about this".

What the screen still needs, which this item doesn't build (L3.10 places it on SY-33):

- a row for a `check` entry in a project's checklist, beside the asks file's rows and the harness runs' rows (today `ProjectsView` skips kinds it doesn't know);
- the finding asks of `project: false` groups in the Workspace entry;
- "Ask about this" on a finding ask, opening the chat scoped to the project.

## Results

- `cargo test -p sy-plan project_asks`: one ask per owner finding, the same id across runs, corrections and self-settled findings left out, two issues about one file merged, conflicting facts as `decide`, first-seen dates kept, an ask closed when its finding clears and reopened as new when it comes back, the owner's file standing in for an ask, and (T2) no workspace byte changed.
- `cargo test -p sy-service project_checks`: the same through the service calls, including `project_work`'s `check` row at the end of the order, the record kept beside the proposals, and (T2) no workspace byte changed by `project_checks` or `project_work`.
