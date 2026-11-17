# Leases

A lease is a claim with a time limit.
One session holds it on one thing: a context item, a path pattern or a branch.
It is exclusive or shared.
This is Stage L item L5.4 ([plan 18 §6.2 and §6.5](../plan/18-workspace-layers.md#65-sync-across-devices-the-phone-and-sign-in-d254); D238, D239).
The code is `sy_hub::lease`. The shape is [`lease.schema.json`](../../schemas/v1/lease.schema.json).

## How long a lease lasts

A lease says how many seconds it is valid, never a clock time.
Each hub counts those seconds from when it received the lease, on its own steady clock.
So two machines whose clocks disagree still agree on how long a lease has left.

- **The steady clock** only moves forward and keeps counting while the machine sleeps (`sy_hub::steady`). On the Mac it is `CLOCK_MONOTONIC`; on Linux, `CLOCK_BOOTTIME`.
- **After a restart** the time since receipt can't be known. The holder then treats the lease as over, and everyone else counts its whole duration again. A wall clock moved by more than 5 seconds counts the same way.
- **Windows** has no safe steady-clock read yet, so it uses the wall clock and only catches a clock that goes backwards. The fix is a `GetTickCount64` call in `sy-os`.

## The safety margin

The holder stops a little early and everyone else waits a little late.
So the holder has always stopped before anyone else can start.

| Duration | Margin | Holder stops after | Others wait until |
|---|---|---|---|
| 60 s | 6 s | 54 s | 66 s |
| 300 s | 30 s | 270 s | 330 s |
| 2 s | 1 s | 1 s | 3 s |

The margin is a tenth of the duration, at least 1 second and at most 30.
The holder always keeps at least half the duration.

## What a session can do

| Call | What it does |
|---|---|
| `grant` | Takes a lease. A live lease of another session that clashes stops it; the clash comes back with its time left. Two shared leases never clash; any exclusive one does. A pattern clashes with an item it matches |
| `renew` | Takes a new grant on the same thing and releases the old one |
| `release`, `release_session` | Ends one lease, or all of a session's |
| `holds` | Whether the holder may still act: live, and before its early stop |
| `list` | Every lease with its state and seconds left, for the holder and for everyone else. This is what screen SY-61 shows |

A session that ends, or goes lost, has its leases released at the next look.
A session that is killed never says so, so its lease simply runs out on time (exit test X14).

## The grant counter and the commit trailer

Each grant on a target takes the next number.
The holder adds a trailer to its commits: `Sy-Lease: <id> grant=<n>`.
`fence` reads a commit message and says, for each trailer:

- `current`: the lease is held and no newer grant exists;
- `stale`: a newer grant exists, the number is wrong, or the lease ended before the commit;
- `contested`: see below;
- `unknown`: this hub never saw that lease. The hub is advisory, so this doesn't block.

The commit guard (L5.6) stops a stale commit and says a contested one ([scoring.md](scoring.md#the-commit-guard)).

## Leases from other machines

`receive` checks a lease from another hub before it counts (security review LS10).
It is refused, and the refusal logged, when:

- it isn't well formed;
- it names this machine as its holder;
- its key isn't trusted, belongs to another device, or belongs to a removed device;
- its signature doesn't match, because any field was changed;
- it is from another key epoch;
- it was received before (a replay can't restart its time);
- a newer grant on the same target is already known.

The same lease arriving again while it is still live changes nothing.

**Contested, not locked.** Two hubs may grant clashing leases while they can't reach each other.
When one receives the other's, both leases are marked `contested` and both carry on.
Collision scoring (L5.6) flags the pair, and git's merge stays the judge. `sy sessions lease list` shows each pair with its verdict.

## Keys and epochs

Leases are signed with the hub's device key (`device-key` beside `hub.sqlite`; see [pairing.md](pairing.md)).
Its id is `<device>-<8 hex digits>`. Before pairing it was `lease-key.interim` with the id `<device>-interim`; the first load moves it.

- Pairing fills the roster of trusted keys. Only a key with the `full` scope (a desktop) may hold a lease; a phone's key is refused (LS14).
- `trust` adds another desktop's key with no roster entry. It stays for tests and tools that set hubs up side by side.
- `remove_device` stops trusting a device's keys, raises the key epoch by one and drops its live leases. Device removal (L5.18) uses `remove_keys`, its form for named keys: a key paired again later is left alone ([device-removal.md](device-removal.md)).

**What the signature covers:** every field except the signature itself and `state`.
`state` is each hub's own view, so it is never signed and never trusted from another hub.

## Where it lives

Live leases sit in `hub.sqlite`, in schema step 2: the leases, the top grant per target, the lease ids seen, the trusted keys, and the epoch.
Ended leases stay listed for a day.
What happened goes to the git ledger as entries of kind `lease`, `lease-released`, `lease-expired`, `lease-contested`, `lease-refused` and `device-removed`.

## For the items that build on it

| Item | What it finds here |
|---|---|
| L5.5 claims on context items | `LeaseTarget::item`, and `grant` for each claim. Built: an item covers its folder and files ([claims.md](claims.md)) |
| L5.6 scoring and the pre-commit guard | `fence` on the commit message; contested pairs from `list`. Built: [scoring.md](scoring.md) |
| L5.7 handoffs | Built: a lease named in a handoff is kept for the next session and passed as a new grant ([handoffs.md](handoffs.md)) |
| L5.8 the event stream | Lease entries in the ledger; signed leases to send |
| L5.9 the transport | `receive` for each lease that arrives; `ended_remote` when its holder's device says it ended. Built: [transport.md](transport.md) |
| L5.13 pairing | Replace the interim key; call `trust` |
| L5.18 device removal | Built: `remove_keys` ([device-removal.md](device-removal.md)) |
