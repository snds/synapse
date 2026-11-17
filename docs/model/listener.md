# Mute and the listener

A muted source reaches no agent, but the listener keeps checking it.
What changed goes to the listener's inbox.
An adopted item never changes on its own: a change upstream is a notice and, at most, one proposal.
This is Stage L item L2.3 ([plan 18 §4.3, §4.5](../plan/18-workspace-layers.md#43-what-the-user-can-do); security review LS3, LS5).
The rules are in `sy_source::listen`; the tray service runs them in `sy_service::listener`.

## Mute

- A new source starts muted (L2.1). Nothing in it reaches an agent, even items switched on ([switches.md](switches.md#muted-is-not-off)).
- Muting and unmuting are proposals on `sources.lock`, like every write. Undo puts the old bytes back exactly.
- Your own workspace can't be muted. Switch its items off instead.
- Muted and listening is the default, and the recommended pair. Muting a source whose listener is off says so in the proposal: you won't hear when it changes.

## The schedule

- Each source has `listener.every` in `sources.lock`: an ISO 8601 duration such as `P1D`, `PT6H` or `PT30M`, or `off`.
- With no `listener` in the lock, a source is checked once a day.
- Nothing is checked more often than every 5 minutes, whatever the lock says.
- The workspace itself and the holding area are never listened to. The watcher (L3.1) and the import (L6.9) read those.
- The tray service asks once a minute which sources are due, as log watching (L5.3) does. A source that fails to list waits its interval too, and the failure is kept with it.

## What counts as a change

The listener lists each due source through its connector ([connectors.md](connectors.md)) and compares it with the last listing:

- **the commit** (or version) it was read at;
- **each item's content hash**, the same hash `sources.lock` pins. An item whose bytes are in another repository is compared by the commit that repository is pinned at.

New, changed and removed items make one inbox entry per source per check.
The first check of a source only remembers what it holds, so connecting a source doesn't flood the inbox.

Adopted items are also compared with their pins, on every check, the first one too.

## Adopted items (LS5)

When an adopted item's bytes upstream no longer match its pin:

1. **The adopted copy stays as it is.** The listener never writes the workspace.
2. **The inbox entry says so.** The change is marked `adopted`.
3. **If the source isn't muted, one proposal is raised.** It carries the new bytes over the adopted copy and the new pin (hash and commit) in `sources.lock`, applied together or not at all, with exact undo.
   - A further change upstream replaces the waiting proposal; it doesn't add a second.
   - Once a proposal is raised for one upstream state, the same state never raises another, even if the person dismissed it.
   - If the copy was edited after adoption, the proposal says so; the diff shows those edits being replaced.
   - **The update passes the adopt gate's checks first** (L2.4, [adopt.md](adopt.md)). If its new bytes hold hidden text, or it adds or changes a hook or an MCP server, no proposal is made. The inbox entry's change carries `gate` with why, the pass lists it under `stopped`, and the person takes it through the adopt gate, which scans it and asks for each yes. The same upstream state isn't stopped twice.
4. **A muted source's listener only reports.** No proposal is made. Unmuting it lets the next check raise one.
5. **A source that loses its licence drops out** (L2.5, plan 18 T10). The listener reads each adopted item's licence upstream on every check and keeps it in its state. When the pin's licence allowed use and the one upstream now doesn't (none, unreadable, or never copied), no proposal is made: the update is stopped with `gate.licence`. The drift audit reports it ([drift.md](drift.md)).

A linked item (no copy) gets a proposal that moves only its pin.

## Where the listener keeps its state

Its state is not in the workspace.
Writing `listener.last_checked` into `sources.lock` would need a proposal on every check, so the listener leaves that field alone.
It keeps one JSON file per workspace in the app's data folder (`<data>/listener/<hash of the workspace path>.json`):

- for each source: when it was last checked, what it held, the last error, and each adopted item's licence upstream;
- the inbox, newest last, at most 500 entries;
- the proposal raised for each adopted item, and the upstream state it carries.

The file is read and written under a lock, so the service and the command line never write over each other.

## The cache's lock

L2.1 left the connectors' cache unlocked, so two lists of one source at once could move its checkout under each other.
Each checkout folder now has a lock file beside it (`<cache>/git/<key>.lock`).
A list or fetch holds it from the checkout until it has finished reading, across threads and processes.
A second reader waits for the first.

## The command line

- `sy sources mute|unmute <workspace> <source>` saves a proposal.
- `sy sources listen <workspace> <source> <every>|off` saves a proposal.
- `sy sources check <workspace>` runs one pass now over every listened source, due or not.
- `sy sources inbox <workspace> [--read <id>] [--json]` shows the inbox, newest first, or marks an entry read.

## What SY-25 needs (built in L2.9)

The listener inbox screen in Figma (`SY-25 Listener inbox`) reads like mail: a list beside the open entry.

- **The list:** `State::inbox`, newest first. Each row is one `Entry`: its `source`, `at`, and its changes (`added`, `changed`, `removed`, each with the item's `name` and `kind`).
- **The filters:** all; "from muted sources" is `Entry::muted`; "adopted items" is `Entry::adopted()`.
- **The open entry:** source and whether it is muted; commits `from` → `to`; each changed item.
- **The file:** the screen fetches the item with `sy_source::fetch` into a scratch folder to show it. For an adopted item, the waiting proposal (`ItemChange::proposal`) holds the diff.
- **Read state:** `State::mark_read`.
- **Live updates:** the service sends a `listener` event with the new entries' ids, and a `proposal` event for each proposal it raised. The notification links to `sy-app://sources?tab=listener`.

Still to come from other items:

- **The recommendation** in the yellow block ("switch on", "skip", "combine") is the Synapse agent's (L1.3), with overlap evidence (L2.7). The inbox gives it the facts.
- **The licence and the token cost** of a new item: the licence check is the adopt gate's (L2.4); the token count is not computed here.
- **"Adopt…"** goes through the adopt gate (SY-26, L2.4), never straight in.
- **The local API** methods for the inbox (read it, mark read) belong with the Sources place (L2.9).
