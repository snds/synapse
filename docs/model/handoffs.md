# Handoffs and the family tree

A handoff passes one session's work to the next, in any app, with nothing lost.
The family tree shows which session started which.
This is Stage L item L5.7 ([plan 18 §6.2](../plan/18-workspace-layers.md#62-how-it-works); plan 13 §6.5).
The code is `sy_hub::handoff`, `sy_hub::family` and `sy_write::baton`. The shape is [`handoff.schema.json`](../../schemas/v1/handoff.schema.json).

## What a handoff writes

Three things, in the order the next agent needs them. Screen SY-63 shows all three before it is sent.

| Part | What | Who writes it |
|---|---|---|
| **The baton** | The project's `SESSION-STATE.md` Live handoff fields: Next action (always), and Last action, Blocked on and the other standing fields when given | The writer, as a proposal. The hub never writes the workspace |
| **The ready prompt** | Accept the handoff, read the baton, then the next action | The hub, from typed fields only |
| **The notice** | Who hands what to which app, and which leases move or are let go | The hub, for every other live session in the repository |

The workspace's own protocol is the same baton: the next agent reads the Live handoff first ([AGENTS.md](https://github.com/snds/workspace/blob/main/AGENTS.md#multi-agent-continuity--handoff)).
Synapse only makes the write safe and tells everyone else.

### The baton write

`sy_write::baton::set_fields` changes only the named fields:

- Each field's bullet is its first line and the indented lines under it. Its label stays as written; only the text after it changes.
- A missing field is added after the Live handoff's last bullet.
- A value is one line, at most 2,000 characters, with no `<!--` marker. A pasted block is refused.
- A field inside a marked region (a view, a fact, a pinned block) is refused.
- A baton with no Live handoff is refused (the `batons.template` check asks for one).

The change goes into a proposal, so compare-and-swap and undo apply.
If another session wrote the baton in between, applying it is refused and nothing is lost.
`sy sessions handoff offer … --baton <path> --root <workspace>` saves the proposal for review, like every other fix.

## Leases move without a gap

A lost lease is the usual way a handoff goes wrong. So:

- **Kept while it waits.** A lease named with `--pass` is kept for the next session. The sweep doesn't release it when the old session ends, and another session can't take it.
- **The old holder lets go.** From the offer on, the old session may no longer act on it (`holds` says no).
- **Its time still runs.** A handoff never stretches a lease. If nobody takes over in time, it runs out as usual (exit test X14 still holds). It is reported as `ran-out`, never revived.
- **Passed in one step.** When the next session accepts, each live lease is released and a new grant is made for it in the same transaction. Same target, mode and duration, counted from the accept.
- **The grant counter rules hold.** The new grant takes the next number on the target. A late commit with the old `Sy-Lease:` trailer is then `stale`. The accept prints the new trailer.
- **It is signed like any grant.** The new lease is signed by this machine's key, so another hub checks it like any other (LS10). A contested lease stays contested.
- **Let go at once.** Leases named with `--let-go` are released when the handoff is offered.

**This machine only, for now.** The next session accepts on this hub, so leases pass between sessions here. A handoff to a session on another machine needs the event stream and the transport (L5.8, L5.9).

## A handoff's life

| State | Means |
|---|---|
| `offered` | Waiting for a session of the named app (or the named session) in the same repository |
| `accepted` | Taken: the leases passed, and the taker joined the family tree |
| `cancelled` | Called off. Kept leases stay with the old session if it is live, and are released at the next look if not |
| `lapsed` | Nobody took it in 7 days. Kept leases go back as for a cancel |

Only a live session in the same repository, running in the named app, can accept.
A session can't take over from itself, and a handoff is accepted once.

Ended handoffs stay listed for 30 days. The ledger keeps every step: `handoff`, `handoff-accepted`, `handoff-cancelled`, `handoff-lapsed` and `lease-passed`. In the event stream ([events.md](events.md)) these, and the tree's `family` entries, are all in the `handoff` family.

## The family tree

Each session has at most one parent, and how it began:

| How | Means |
|---|---|
| `started` | A person started it. No parent |
| `forked` | From its parent: a new worktree or branch from the same work |
| `side-chat` | A side chat beside its parent; its outcome goes back to the parent |
| `took-over` | Took over from its parent in a handoff (written by accept) |

- **Set once.** A parent never changes once recorded, and a loop is refused. A session with no parent yet can still learn one.
- **Across apps.** A Claude Code session can fork a Codex one. A parent this machine never saw (another device's, until sync) is drawn as `elsewhere`.
- **Kept a month.** Sessions leave the registry a day after they end. Their family rows stay 30 days, and the ledger keeps every link (kind `family`).

`family::tree` returns nodes oldest first, and edges. Each node has a state: `live`, `waiting` (live, with a handoff it offered not taken yet, or paused writes), `ended` or `elsewhere`. Each edge has how it began and what passed along it. An offered handoff is a pending edge with the app it goes to.

## Commands

```
sy sessions handoff offer <session> --to codex --next "…" [--last "…"] [--blocked "…"]
    [--pass <lease>,…] [--let-go <lease>,…] [--to-session <id>] [--project <name>]
    [--baton <path> --root <workspace>]
sy sessions handoff accept <handoff> --id <session>
sy sessions handoff cancel <handoff> [--why "…"]
sy sessions handoff list
sy sessions handoff notices --id <session>
sy sessions tree [<repo>]
sy sessions link <session> <parent> fork|side-chat|took-over [--via "…"]
```

Every one takes `--json`.

## For the screens and the items that build on it

| Who | What it finds here |
|---|---|
| SY-63 Handoff | `offer` returns the handoff (prompt, notice, the leases that move or are let go, who is told) and the baton's proposal with its diff. The "Hand to" chips need the live or connected apps: the registry's live sessions' surfaces, plus the apps `sy setup` wired (L5.2) |
| SY-64 Family tree | `family::tree`: nodes with app, machine, how each began, when, and live, ended, waiting or elsewhere; edges labelled with what passed. The selected session's claims come from the registry and `lease::list` |
| L5.2 session-start hook | `handoff::pending_for(repo, surface)` for a new session to show first, and `take_notices(session)` for each live one. Linking a fork or side chat at start (`family::link`) where the app says which session it came from |
| L5.8 the event stream | Built: the new kinds above are in the stream's `handoff` family |
| L5.9 the transport | Handing to another machine: carry the offer, and pass leases through `receive` there |
| L5.19 the Coordination place | Built: SY-63 offers and cancels handoffs, and SY-64 draws the tree ([coordination-and-devices.md](../stage-l/coordination-and-devices.md)) |

Still to come: the baton fragments merge of plan 13 §6.5 (two fragments that disagree on Next action keep both and ask) belongs with the checkpoint work, not here.
