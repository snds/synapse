# The last-run view

The last-run view shows what really happened on a harness's run, on the same diagram as the design view.
It is Stage L item L4.4 ([plan 18 §5.4](../plan/18-workspace-layers.md#54-harnesses-you-can-see-and-manage), D248), screen SY-42.
It is built only from hook events. Nothing is inferred from the design.

## Where the events come from

The hooks write gate events into the hub's stream with `record_gate_in` ([events.md](events.md#gates)).
Each one carries the harness run the session is in: `harness` and `run`, two ids.

| Hook | Writes | Gate id |
|---|---|---|
| `sy sessions hook pre-tool` (Claude Code's PreToolUse on edits) | one event per edit: `allow`, or `block` when Synapse paused the write; the file, relative to the worktree; how long the check took | none, or `sy.pause` |
| `sy sessions hook stop` | the agent stopping, only inside a harness run | none |
| `sy harness hook stop <workspace>` | one event per criterion the harness gate decided: `allow` (pass), `block` (fail), `warn` (a `should` that failed), `ask` (waits on a person). The tool is the check that decided it | the criterion's id |

- A hook finds the session's run in the harness gate's run store: `--runs <dir>`, else the store of the hook's working folder or the nearest folder above it that has one. `sy harness start` opens the run.
- An edit outside any harness run is still logged, with no run. "Make this a skill" (L7.3) reads those.
- `sy harness hook stop` takes `--store <hub dir>` like the sessions hooks.
- Every hook fails open. A log that can't be written never stops the agent.
- An event holds names, a path and a duration. It never holds a prompt, the tool's input or a file's content (LS8, LS12). The X12 test plants a canary in all of those and checks the hub's folder.

## Where an event lands

`sy_service::last_run` lays a run's events onto the design graph's nodes.

- **A gate id of this harness** lands on `gate:<id>`. Allow and warn are Ran; block and ask are Blocked. The self-check ran with it, and so did the tools that decide that criterion.
- **A PreToolUse decision with no gate of this harness** is the work itself. An allowed edit means the work step ran. Synapse's write pause (`sy.pause`) stops the work step: Blocked.
- **A `Read`** with a path lands on the read node of that file. The hooks don't send reads yet (L5.2's matcher is edits only), so reads stay idle.
- **Skipped.** Once the harness gate has run, a gate it never decided was skipped. So was a tool that serves only skipped gates.
- **Idle.** A node no event names stays idle.

A run is Blocked when any node is still blocked at its end, Passed when the harness gate ran and nothing is blocked, else Unfinished.
A gate that blocked and later passed (fixed, then gated again) isn't where the run stopped.

## Which run is "last"

`sy_hub::stream::gate_runs(store, harness)` groups a harness's gate events by run, newest first by their last event, at most 20.
The first is the last run. The picker in the app chooses another; the address keeps it as `run`.

## The service and the app

- The service method is `harness_last_run` (params `id`, optional `run`). It answers a `LastRunView`: the runs for the picker and the chosen run laid out.
- The app draws it at `/harnesses?tab=diagram&harness=<id>&view=last-run` (`app/src/places/harnesses/diagram/`, `app/src/lib/harness-run.ts`).
- The canvas is the design view's, so nothing moves when the view switches. Graph Node draws Ran, Skipped and Blocked, each with its own icon and head word as well as its colour. Edges the run went along take the live colour.
- **Replay** steps through the events. A progress bar and the step and its time in words show where it is. Step back and forward move one event. Choosing a row in the event table moves the replay there.
- A dot pulses along the edges into where the replay is. With reduced motion there is no dot.
- The event table is the proof: each event in order, with what happened and its result.

## Exit test X12

`crates/sy/tests/x12_last_run.rs` runs it end to end through the real commands.

1. `sy harness start` opens a run of `research.finding` for a Claude Code session.
2. The session starts and makes one allowed edit through `sy sessions hook pre-tool`.
3. The plant: another session leases the file and a person puts it first.
4. The session's next edit of that file is paused: the hook exits 2.
5. The hub's stream holds both decisions, typed, in the run. The view's last run is Blocked, stopped at the work step, and nothing else is drawn as having happened.

A second test fails a criterion at Stop (a quote over 15 words) through `sy harness hook stop` and checks it shows Blocked at `gate:c4`, with the judged gate skipped.

Run them with `cargo test -p sy --test x12_last_run`.

## What it doesn't do yet

- The diagram has no node for Synapse's own write pause, so a pause shows at the work step it stopped. L4.5 settled this: it stays that way ([node-panel.md](node-panel.md#synapses-write-pause)).
- The blocked gate's detail, fix and override are L4.5's (SY-43): see [node-panel.md](node-panel.md).
- Unicron has no slider, so the replay scrubs with step buttons and the event table rather than by dragging the bar.
