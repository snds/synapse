# The hub: live state and the git ledger

The hub is the coordination engine, one per machine.
It grew out of `sy-session` and is now the crate `sy-hub`.
This is Stage L item L5.1 ([plan 18 §6](../plan/18-workspace-layers.md#6-layer-3-coordination), §9; D239).

It holds three things:

- **The registry** from plan 13: sessions, claims, reserved numbers, paused paths and the collision score. Its behaviour is unchanged.
- **Live state in SQLite**: who holds what right now.
- **A git ledger**: what happened, kept for good.

The hub is advisory (D239).
Nothing in project work waits on it.
When it can't be read, the hooks let the write through (security review LS11).

## The crates

New code depends on `sy-hub`.

`sy-session` still exists so that `sy`, `sy-service` and `sy-harness` build unchanged.
It holds no code of its own.
It re-exports everything in `sy-hub`, so `sy_session::registry::Store` and the rest still resolve.
Callers move to `sy-hub` when they are next changed, and then `sy-session` is archived.

## Live state

The state lives in one SQLite file, `hub.sqlite`.
It sits in the app's data folder, in `…/sy/sessions/`, where the registry always lived.
`sy sessions … --store <dir>` points at another folder.

- **One change at a time.** Each change runs in one write transaction, so the CLI, the hooks and the service never overwrite each other. A change that fails saves nothing.
- **Rows keep their whole record.** Each row holds the record as JSON, beside the columns a query needs. A new field needs no new table.
- **It is live, not durable.** Delete the file and only who holds what right now is lost.
- **The log in view is short.** It shows the newest 500 entries. The ledger keeps them all.
- **The device id.** Each hub makes a random id once, `d-` and 32 hex digits, and keeps it in the file. It names this machine's line in the ledger. It is not a secret. Pairing (L5.13) ties it to a device key.

### The schema grows by numbered steps

Each change to the tables is one more entry in `sy_hub::store::STEPS`.
Each step runs once, in order, and `PRAGMA user_version` records how far the file has got.
Never edit a step that has shipped; add a new one.
Step 2 is leases (L5.4); step 3 is the notice seen marks (L5.2, `sy_hub::seen`). Step 4 is the event stream's `data` column (L5.8); step 5 is handoffs and the family tree (L5.7); step 6 is the transport's peers and read view (L5.9).

A file from a newer Synapse is refused and left alone.

### From the old registry

Before L5.1 the registry was `registry.json` in the same folder.
The first time the hub opens, it reads that file in.
Then it renames the file to `registry.json.imported`.
A file that doesn't read is renamed to `registry.json.unreadable` instead, because it only held live state.

## The git ledger

The ledger is a bare git repository the hub owns, `ledger.git`, beside `hub.sqlite`.

- **It touches no project.** No project's branches, index, working tree, refs or hooks are read or moved. It also writes nothing in the workspace, so no proposal is needed.
- **One line per device.** Each hub writes only its own ref, `refs/hub/<device>`. Each record has one writer, so nothing ever needs merging. The event stream (L5.8) and sync (L5.9) carry these refs.
- **One file per day.** Each commit adds lines to `events/YYYY-MM-DD.jsonl`. A line is never changed or removed.
- **It is written as things happen.** After every change that logged something, the hub writes the new entries in one commit. If that fails, they wait in SQLite and go with the next change. The change itself has already succeeded.

Each line is one entry:

| Field | What |
|---|---|
| `device` | The hub that wrote it |
| `seq` | Its number on that hub, rising |
| `at` | When, in seconds since 1970, by that hub's clock |
| `time` | The same, as an ISO 8601 time in UTC |
| `repo` | The repository it's about, as its shared git folder |
| `kind` | `begin`, `end`, `lost`, `item`, `claim`, `release`, `pin`, `reserve`, `paused` or `cleared` |
| `session` | The session, when there is one |
| `what` | What happened, in a sentence |

`device` and `seq` together name an entry once.
A reader drops a repeat, which a crash between writing and marking can leave.

`sy sessions ledger` shows the last 50 entries (`--all` for every one, `--json` for the records).
In code, `sy_hub::ledger::read` returns every entry, oldest first.

## For the items that build on it

| Item | What it finds here |
|---|---|
| L5.2 app setup | `registry::begin` from each app's hooks; `seen` for the notice marks ([app-setup.md](app-setup.md)) |
| L5.3 log watching | Sessions register through `registry::begin`, like the hooks. Built: [logwatch.md](logwatch.md) |
| L5.4 leases | A new schema step for a `leases` table, beside `claims` |
| L5.7 handoffs | Built: [handoffs.md](handoffs.md). Schema step 5 adds the family tree and handoffs; the ledger gains `handoff`, `handoff-accepted`, `handoff-cancelled`, `handoff-lapsed`, `lease-passed` and `family` |
| L5.8 the event stream | The per-device `seq` and the log. Built: [events.md](events.md). What leaves is a signed batch with the persona walls applied, not the ledger's ref |
| L5.9 the transport | The refs to send. Only live presence needs the network; claims fall back to git (LS11). Built: [transport.md](transport.md); schema step 6 is its peers and read view |

The ledger keeps every repository's entries for this machine together.
Before sync sends any of it, it must apply the persona walls (D15): an employer repository's entries stay on the work machine.
So the ledger itself stays on this machine. Sync sends the event stream's signed batches, which apply the walls first ([events.md](events.md#leaving-the-machine)).
