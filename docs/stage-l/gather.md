# Gather what I already know

Stage L item L1.7, [plan 18 §3.1](../plan/18-workspace-layers.md#31-agent-chat-on-every-screen) and [§5.5](../plan/18-workspace-layers.md#55-the-growth-loop), screen SY-03.

**In short:** you name a topic.
Synapse finds what your workspace and your switched-on sources already say about it.
The compiler drafts a note or a skill in your workspace's own style, and your connected agent writes it from those sources only.
Every source the draft drew on is named, with its path and its hash.
The draft comes back as a proposal; nothing is written until you approve it.

## How it runs

1. **Find.** `sy-service`'s `gather::find` reads the one index (`sy_index::items`, L3.2).
   It ranks live items by the index's full-text search over the workspace and by words in every live item's name, key and description.
   It keeps up to eight.
2. **Outline.** `sy_harness::compile::topic_draft` is the compiler's draft step with no role behind it.
   A note is a knowledge note; a skill is a spoke with no hub yet.
   It follows the workspace's conventions (D127) and goes where they put new ones.
   A note goes in the knowledge domain most of its sources sit in.
3. **Write.** The agent gets the outline and the numbered sources, fenced as `<source-data>` (`sy_harness::gather::prompt`), through `Bridge::start_packed`.
   It is told to write from those sources only, to cite them as `[n]`, and to end with a Sources list.
4. **Check.** `sy_harness::gather::finish` refuses an answer that cites a number it wasn't given, lists a source it never cites, or leaves a writing prompt in.
   Then the engine writes the Sources section itself: each source's path, where it came from, its hash, and what was taken.
5. **Propose.** The file goes through `propose_change`, like any agent's write: Synapse's own harness (L1.4), review context and the proposal store.
   The rule it serves is the layout rule that types its path (`layout:<pattern>`).
   Its effect: a skill is tested by routing (the topic should load it); a note by the rule of three (pattern `gather-<name>`: the topic shouldn't need gathering again).
   L1.5's review context and evaluator record ride along when that item lands.

## Local only

- **Live items only.** A muted source's items are never read (LS3). The test plants a canary in a muted source and checks the agent never sees it.
- **Nothing is fetched.** A source's item is read where it already sits on this machine: a local folder, or a local repository's working tree. A remote source's item is left out, and the page says so.
- **The hash must still match.** An item whose bytes changed since its source was listed is left out, with the reason.
- **No web.** The agent runs through the bridge with Synapse's tools only, and the prompt says to use nothing but the sources given.

## The screen (SY-03's main column)

`app/src/places/draft/DraftView.tsx`, at `/draft?id=<gathering>`, under Knowledge.

- The head: what it is ("Workspace // New note // draft"), the topic, where it stands, and the actions.
- The draft in a code block, labelled with its path and size. While the agent writes, it shows the compiler's outline.
- The sources table: number, where (with a short hash), and what the draft took.
- **Review proposal** opens the proposal where proposals are reviewed (SY-04). **Make it a skill** runs the same gathering as a skill.
- With nothing open, a short form asks for the topic and whether it's a note or a skill.
- In the chat, "Gather what I already know about …" starts a gathering and opens this page.

The local API is `gather_start` (`id` is the account, `topic`, `kind`: note or skill) and `gather_run` (`id`). The first `gather_run` after the agent finishes checks the answer and saves the proposal.

## Not yet

- **The chat's side of SY-03.** The design shows the agent's words in the chat ("I searched…", the one conflict, where it goes). Today the chat hands off to the page, and the page states the outcome.
- **Line numbers and a right-aligned size in the code block.** Unicron's CodeBlock has neither, so the size sits in its label.
- **Gatherings live while the service runs.** They aren't kept across a restart; the proposal they saved is.
- **Remote sources.** An item only reachable over the network is left out. Reading a cached checkout without fetching would need a read-only path in `sy-source`.
