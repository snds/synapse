# The event stream

The event stream is the hub's live state as one log per device.
Each event is numbered on the machine that wrote it, read in that order, and signed before it leaves the machine.
This is Stage L item L5.8 ([plan 18 §6.2 and §6.5 "What syncs"](../plan/18-workspace-layers.md#65-sync-across-devices-the-phone-and-sign-in-d254); D15, D239).
The code is `sy_hub::stream`.

## One writer per record

- Every event belongs to the hub that wrote it. Another hub and the phone keep a read view of it and never write into it.
- So nothing ever needs merging.
- Events are the same entries the hub already logs (`events` in `hub.sqlite`, then the [git ledger](hub.md#the-git-ledger)). The stream adds no second log.

## Order

- `device` and `seq` name an event once. `seq` rises on each hub and is never reused.
- Within one device, `seq` is the order. Across devices there is no shared order. A screen sorts by `at` only to show them together.
- A reader keeps one cursor per device: the last `seq` it has.

## What an event holds

| Field | What |
|---|---|
| `device` | The hub that wrote it |
| `seq` | Its number on that hub |
| `at`, `time` | When, by that hub's clock, in seconds and as ISO 8601 UTC |
| `repo` | The repository it's about, as its shared git folder. The persona walls are decided by it |
| `kind` | What happened, such as `claim` or `lease-released` |
| `family` | The group the kind belongs to (below) |
| `session` | The session, when there is one |
| `what` | A sentence of ids, paths and counts, at most 300 characters |
| `data` | Typed facts, only for some kinds: `hook`, `tool`, `outcome`, `gate`, `path`, `ms`, and the harness run, `harness` and `run` |

### Families

| Family | Kinds | From |
|---|---|---|
| `session` | `begin`, `end`, `lost`, `item`, `pin` | The registry (L5.1), hooks (L5.2), log watching (L5.3) |
| `claim` | `claim`, `release`, `reserve`, `paused`, `cleared` | The registry |
| `lease` | `lease`, `lease-released`, `lease-expired`, `lease-contested`, `lease-refused`, `device-removed` | [Leases](leases.md) (L5.4) |
| `gate` | `gate` | A hook's decision (below) |
| `handoff` | `handoff`, `handoff-accepted`, `handoff-cancelled`, `handoff-lapsed` (any kind starting `handoff-`), `lease-passed` and `family` | [Handoffs and the family tree](handoffs.md) (L5.7) |
| `other` | Anything else | A later item; it flows through with no change here |

### Gates

A gate event records one hook decision: the hook, the tool, the outcome (`allow`, `block`, `ask` or `warn`), the gate's id and the file it was pointed at.
It is typed. There is no field for a command, new text or a prompt, so none can be stored.
`Gate::from_claude_hook` reads only the session, the hook's name, the tool's name and the file path from a Claude Code hook's input.
A path inside the session's worktree is kept relative to it.
`record_gate` writes it. `record_gate_in` also names the harness run it belongs to, as two typed facts, `harness` and `run`.
The hooks call it: `sy sessions hook pre-tool` and `stop`, and `sy harness hook stop` for each criterion it decided (L4.4).
The last-run view reads them, and exit test X12 checks them: [last-run.md](last-run.md).

## Reading it on this machine

- `stream::since(store, after, limit)` gives this hub's events after a number, oldest first.
- `stream::Subscription` follows the stream for the service and the app. It can filter by repository, session or family. `poll` returns what's new; `wait` waits up to a time limit. It reads the hub's file, so it sees what the CLI, the hooks and the service write, from any process.
- A cursor older than what `hub.sqlite` still keeps is filled from the git ledger. If the ledger couldn't be written for so long that entries were dropped, the batch says `missed`.
- `sy sessions events [--since <n>] [--follow] [--json]` shows the same at a terminal.

A local read shows every repository. The walls apply when events leave the machine.

## Leaving the machine

`stream::outbound` makes the next batch to send. It does three things in order.

1. **The persona walls (D15).** Each event's repository is classed. Only the open class, `personal`, leaves. An employer repository's events stay on this machine, as do those of any other walled class and of a repository whose class can't be told. The batch doesn't say how many stayed.
2. **Plain text only.** A sentence is cut to 300 characters. An event with a control character or an unknown `data` key stays.
3. **Signing.** The batch covers every sendable event in a range of numbers, `after` to `through`, and is signed with the device's key.

The hub holds no policy. The caller passes the classing in:

- `ByRemotes::new(f)` reads each repository's remotes and asks `f` for the class. The service passes `sy_access`'s `engine::classify` over the access policy (D145), the same rule the gateway uses.
- `Closed` classes nothing, so nothing leaves. It is the safe default.

Encryption is the transport's job (L5.9, L5.10; security review LS12). Built: [transport.md](transport.md#never-in-the-clear-ls12).

### The signing seam

- `stream::Signer` is the seam. The hub's device key (`device_key::DeviceKey`, made by L5.13) fills it. `InterimKey` is its old name.
- Leases and the stream use one key and one roster of trusted keys. A phone's key may not send a stream (LS14).
- The signature covers a domain tag, the version, the device, the range, every event and the key's id.

## Arriving from another machine

`stream::accept(store, batch, cursor)` checks a batch before its events count. It is refused when:

- its key isn't trusted for that device, or the device was removed (`lease::remove_device`);
- its signature doesn't match, because anything in it changed;
- it starts before the reader's cursor (a replay) or after it (a gap);
- an event is out of order, outside the range, from another device, or carries more than the stream allows;
- it claims to be from this machine.

Keeping the read view, and asking again after a gap, is the transport's job (L5.9). Built: [transport.md](transport.md).

## Never in the clear

No prompt, transcript, file content or diff is ever an event (§6.5; LS12).
The registry and leases write sentences of ids, paths and counts. Gates are typed.
The test `a_canary_in_a_hook_never_reaches_the_hub_the_ledger_or_a_batch` plants a canary in every field of a hook's input. It is never found in the hub's folder, the ledger's history or a signed batch.
The test `employer_walled_events_never_leave_the_machine` checks that an employer repository's sessions, paths and remotes are never in a batch.

## Where it lives

Schema step 4 adds one column, `data`, to the hub's `events` table.
Ledger lines carry `data` when an event has it. Lines written before have none and still read.

## For the items that build on it

| Item | What it finds here |
|---|---|
| L5.9 the transport | `outbound` with `ByRemotes` over the access policy, then encrypt and send; `accept` on arrival, then keep the read view and the cursor per device |
| L4.4 the last-run view | `gate_runs(store, harness)`: the harness's runs from the `gate` family, newest first (built: [last-run.md](last-run.md)) |
| L5.2 hooks | `record_gate_in` from each hook's decision (wired by L4.4) |
| L5.13 pairing | A `Signer` over the device key, and `lease::trust` for each paired device |
| L5.14 the phone | The same signed batches. The PWA checks them as `accept` does |
| L5.18 device removal | `lease::remove_device` also stops its batches being accepted |
