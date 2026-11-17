# The diagram's side column

The harness diagram has a column on its right. It shows the node you chose, or why the run stopped at it.
This is Stage L items L4.7 (the node side panel, screen SY-41) and L4.5 (gates as pause points, screen SY-43), from [plan 18 §5.4](../plan/18-workspace-layers.md#54-harnesses-you-can-see-and-manage).

## Choosing a node

- Choosing a node on the canvas selects it. The address keeps it as `node`: `/harnesses?tab=diagram&harness=<id>&node=gate:c4`.
- Choosing it again, or Escape, clears it.
- With nothing chosen, the design view shows an empty panel that says to choose a node. The last-run view shows the run's events ([last-run.md](last-run.md)).

## The node panel (SY-41)

The panel shows what the node is, as its kind needs. The words come from `nodeFacts` in `app/src/lib/harness-panel.ts`.

| Kind | Shows |
|---|---|
| Read | What it is (its place in the load chain, and whether it's read before the work), its file, the file's hash (from `file`), its L1 summary when the workspace has one (from `workspace_item`), and its source. A read the workspace lacks says what it needs. |
| Gate | Its criterion and level, the check that decides it, and who decides it (a check, a judge, a person, or nothing yet). |
| Tool | Its name, whether the workspace supplies it, what it checks, and its file when it has one. |
| Step | What it does. |

Under that come the node's edges in words, incoming first ("Checked after Self-check", "Calls sy check values.on-token").

Two actions end the panel:

- **Open the file** opens the node's file as a peek over the diagram. Only a node with a file has it.
- **Ask about this** opens the chat scoped to the node. The scope is the node's file, or the harness's own file when the node has none. A harness from the library has no file in the workspace, so a gate of it can't be asked about yet.

The chat keeps that scope until the address changes. This is the chat's `ask(scope)` (`app/src/shell/chat/ChatPanel.tsx`).

## A gate that blocked (SY-43)

On the last-run view, a node the run left blocked shows the gate panel instead. "Show where it stopped" on the run panel chooses the node the run stopped at.

The detail comes from the run's own record: the `harnesses` read, which holds each criterion's result and the check's note. Nothing is guessed. `holdOf` builds it.

- **Why it stopped** is the screen's one Needs You block. A failed check says how many problems it found.
- **The evidence** lists each problem the check found, one per row. The checks join their problems with "; ", so the panel splits on that.
- **The line under it** names the check and when it ran, from the hook event that stopped the run.

### The ways out

| The gate | Ways out |
|---|---|
| A check failed | **Fix with the agent** opens the chat at the file the run's work was written to (its last edit), with the fix drafted in the composer. The person sends it. The agent's change comes back as a proposal, and the gate runs again when the agent next stops. **Override** asks for a reason, then records a pass. |
| Only a person decides it | **It meets this** and **It doesn't**. |

An override is a person's decision. It goes through the gate's existing decision flow: the app calls `harness_decide` with the run, the criterion, `pass` and the reason, and the service records it as the owner's (`sy_harness::gate::decide`).

- Only the window can call `harness_decide`. No agent tool reaches it.
- The decision counts the next time the run is gated. Until then the diagram still shows the gate blocked, since it is drawn only from events.
- Once recorded, the panel shows the decision in place of the ways out.
- A run gated against a harness that changed since review takes no decision. The panel says so and turns the ways out off, as the gate would refuse them.
- When the run's record isn't in this workspace, the gate still shows, but takes no decision.

### Synapse's write pause

Synapse's write pause (`sy.pause`) stops the work step, not a gate. L4.5 keeps it that way: the pause gets no gate node of its own.

- The diagram is built from the harness's files (D248), and the pause isn't in them. It comes from coordination: another session holds the file.
- A node for it would show on every harness's design view, though most runs never pause.

So a paused work step shows the gate panel without the Needs You block. It says what was paused and that it goes on once the file is free. No one overrides it here.

## What it doesn't do yet

- The checks record what they found, not where. The design's "Where" column waits on checks that report a place in the file.
- A gate of a library harness can't be asked about: the chat needs a file in the workspace to scope to.
- The Fix prompt is drafted from the check's note. It doesn't start the agent by itself.
