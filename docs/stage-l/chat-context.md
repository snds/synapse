# The chat scoped to an item

Stage L item L1.3, [plan 18 §3.1](../plan/18-workspace-layers.md#31-agent-chat-on-every-screen), threat LS1, screens SY-02 and SY-03.

**In short:** every screen has a chat on its right, about what the screen has open.
A run starts with that item and its directions, packed as data, not the whole workspace.
Anything the agent would change comes back as a proposal.

## The packer

The code is `crates/sy-service/src/bridge/pack.rs` (`pack::Context`).
It replaces L1.2's stand-in, `Pointer`, as the bridge's packer.
The bridge puts its output between the preamble and the person's words.

What it packs, in order:

1. **One line on the scope:** the item's path and what the screen calls it ("this skill").
2. **The directions list:** each step an agent reads, in order, with why, its size in tokens, the start of its hash, and whether its text is packed below.
3. **The item's own text.**
4. **Each step's text**, in the directions' order, while the budget lasts.
5. **What didn't fit**, by path, so the agent can `read` it.

The rules:

- **A budget.** About 8,000 tokens (`pack::BUDGET`), counted as `directions` counts: four bytes a token. The item gets the room first. An item too big on its own is cut, and the cut is said. A step either fits whole or is named.
- **Fenced as data (LS1).** Every text goes through `mcp::bounded`, the same bounds as the `read` tool. It sits inside `<item-data>`, a closing tag in the text is defused, and hidden characters show as `[U+200B]`.
- **The tools' own checks.** Texts are read through `Surface::item_texts`, with `read`'s checks: indexed, not excluded, on the walk, outside `.git`. One index refresh covers them all.
- **A whole-workspace chat** gets `Pointer`'s line: start with `rules`. So does a chat whose tools can't open, with the reason.

## Directions: the seam for L3.4

`pack::Directions` gives an item's steps.
Until L3.4 builds `directions(item)` with summaries, `pack::ToolDirections` asks L1.1's `directions` tool.
That follows the router's load chain and hashes each step.
L3.4 swaps in its own `Directions`; nothing else in the packer changes.
The test `directions_are_a_seam_for_l3_4` shows the swap.
L3.4 built it: `pack::SummaryDirections` is the default ([directions.md](../model/directions.md)). A step read at L1 packs its summary, inside the same bounds, in place of the file (`l3_4_directions_pack_a_fresh_summary_in_place_of_the_file`).

## The chat panel

The code is `app/src/shell/chat/ChatPanel.tsx`, with its plain logic in `app/src/lib/chat.ts`.

- **On every screen.** It is the content's last column, beside the page (SY-02). Closed, it is a rail with one button. Where there's no room for a column, it opens as a sheet. ⌘J and "Chat about this" in the command menu open it.
- **Scoped by the address.** A skill, a note, a graph node, a project, or a peek of one of these. Anywhere else it is about the whole workspace. A scope is only ever a plain path inside the workspace.
- **One thread per scope** while the app is open, so going back to an item finds its chat.
- **Runs through the bridge.** `bridge_start` with the scope, then `bridge_run` every 0.8 seconds while the run goes on. Stop calls `bridge_stop`.
- **The account** is the first connected one the bridge can run. With none, sending is off and the chat links to Agents.
- **Proposals show as cards.** A reply that used `propose_change` or `propose_retire` shows the proposals saved while it ran. Review proposal opens the proposal where proposals are reviewed. The review itself is L1.5's.

In a plain browser the sample answers the `bridge_*` calls (`app/src/mock/chat.ts`). A question that asks for a change leaves a sample proposal.

## Not yet

- **SY-03's main column.** The chat side of SY-03 is this thread. The draft shown with its numbered sources is L1.7's, which drafts from local knowledge.
- **The panel's width.** Unicron's side panel is 312 wide; the design draws 360.
- **A scope header component.** DESIGN-L's G13 is built in the Figma library but not in Unicron yet, so the header is drawn from the type roles. Unicron should ship it.
- **Which account.** The chat takes the first account. Picking one is for Settings (SY-90) and Connect an agent app (SY-91).
- **Telling a run's proposals exactly.** Bridge events carry tool names only, so a run's proposals are the ones saved while it ran.
