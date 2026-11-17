# The transport

The transport carries live state between the hubs on a person's devices.
It sits behind the hub, tries one route after another, and seals every frame before any route sees it.
This is Stage L item L5.9 ([plan 18 §6.5 "How devices reach each other"](../plan/18-workspace-layers.md#65-sync-across-devices-the-phone-and-sign-in-d254); D15, D239; security review LS11 and LS12).
The code is `sy_hub::transport`, with `sy_hub::seal`, `sy_hub::links` and `sy_hub::gitdrop`.

## What a frame carries

One frame goes from one hub to one other device each round. It holds:

- **the event batch** from [the event stream](events.md): this hub's events after the point the other device says it has read, with the persona walls applied and signed;
- **every live lease this hub granted**, each signed by the holder ([leases.md](leases.md)), with its repository named by its root commit, so the other machine finds its own clone;
- **the ids of leases that ended here**, so they end on the other device too;
- **how far this hub has read the other device's stream** (`ack`), so its next frame starts there.

Frames are numbered. A frame older than the last one read from that device changes no lease.

## The order of routes

Each round, every paired device gets its frame by the first route that takes it.

| Order | Route | What it is | Built here |
|---|---|---|---|
| 1 | `direct` | The local network or Tailscale, over TCP. A peer's addresses are tried in order: its local one, then its Tailscale one | `links::Direct` |
| 2 | `iroh` | Peer to peer by public key, between desktops | The seam only: any `Link` whose route is `iroh` slots in here |
| 3 | `relay` | The Synapse relay, hosted (D256) or on a home server (D258) | The client: `links::RelayLink` over a `Mailbox`. The server and its protocol are L5.10 |
| 4 | `git` | A git remote both devices reach, when nothing else does | `gitdrop::GitDrop` |

A round never fails because a route is down.
The report says which route each frame took, or that nothing reached a device.

### Why iroh isn't in yet

iroh 1.0 brings a large dependency tree (QUIC, TLS, its own relay client).
Adding it changes `Cargo.lock` well beyond this item, and its tests need sockets the offline test rule avoids.
So the route exists in the order and the `Link` trait is the seam.
An `IrohLink` that implements `Link` with route `iroh`, keyed by the same device key, is all a follow-up needs. It should come behind a cargo feature.

## Claims survive through git (LS11, X15)

The last route is a git remote: the person's own, or the relay's git bundle store (L5.10).

- Each hub leaves its latest frame for each device on its own ref, `refs/sy/drop/<from>/<to>`. Only `<from>` writes it.
- The latest frame is enough: it starts where the receiver last read, and it carries every live lease and recent release.
- The drop is a bare repository the hub owns, `drop.git` beside `hub.sqlite`. It touches no project and writes nothing in the workspace.
- A drop is used only when the persona walls put **its own remote** in the open class. An employer remote is never a drop.

The test `with_the_relay_down_claims_survive_through_git` is exit test X15. With the relay down, a claim, a new lease and a release all reach the other hub through git.

## Never in the clear (LS12)

Every frame is sealed on this device for one other device before any route sees it.
Routes, the relay, Cloudflare and git remotes are untrusted transport.
They see which devices talk, when, and how much. They never see what.

- **Keys.** A hub's link key is the X25519 form of its device key. A peer's link key comes from its key in the trusted roster, which pairing fills ([pairing.md](pairing.md)). Only desktops (the `full` scope) get hub frames. So one roster decides who may sign, send and read, and removing a device (`lease::remove_device`) stops all three.
- **The box.** Each frame gets a fresh ephemeral key. The frame key comes from HKDF-SHA256 over two key exchanges, ephemeral-to-receiver and sender-to-receiver, bound to both device ids. Only the named sender could make it and only the named receiver can open it. The body is XChaCha20-Poly1305; the header is authenticated with it.
- **The test.** `every_frame_is_sealed_before_any_link_sees_it` plants a canary in a repository's path, a session id, a lease's item and a claim. It captures every frame the relay saw and every frame in the git remote. None holds the canary, the session id or any field name. Only the receiver opens its frame; a changed frame or a forged sender doesn't open.

## The persona walls (D15)

What a frame carries passes the walls before it is sealed:

- events, through `stream::outbound`;
- leases and their releases, by the same walls, on the lease's repository.

In the service, `sy_service::transport::walls` classes a repository by its remotes under the access policy, as the gateway does (`sy_access::engine::classify`, D145).
Only `personal` leaves.
No policy, a remote that doesn't read, only local remotes, or no matching route: the state stays here.
The test `employer_state_never_leaves_and_an_employer_remote_is_never_a_drop` checks an employer repository's sessions, claims, leases and releases never reach another hub.

## The read view

Each hub keeps a read view of every paired device's stream in `hub.sqlite` (schema step 6):

- `remote_events`: the newest 2,000 events per device, checked by `stream::accept` before they count;
- `peers`: per device, how far this hub has read its stream, how far it has read this hub's, the route each way and when.

A lost frame is sent again: the next frame still starts from the last `ack`.
A hub that lost its view reads a gap, says it has read nothing, and is filled from the start.

In code:

| Call | What it gives |
|---|---|
| `transport::view(store, device, after, limit)` | Another device's events, oldest first |
| `transport::peers(store)` | Each paired device: routes, times, cursors, gap |
| `Transport::status()` | The routes in order, the relay kind, this hub's head, and the peers |
| `transport::forget(store, device)` | Drops a device's cursors and view |

## Screen SY-71 needs

SY-71 ("Sync and transport") reads `TransportStatus` (generated as `app/src/generated/TransportStatus.ts`):

- the routes set up, in order, and whether the relay is hosted or a home server;
- per device: the route the last frame took (or none), when, the route its frames come by, and whether it is behind.

L5.19 built the service call (`transport_status`), the relay choice, and a sync round every 30 seconds over the relay, walled by `transport::walls` ([coordination-and-devices.md](../stage-l/coordination-and-devices.md)). Still to come: the direct route's peer addresses, iroh, and the git drop's remote setting.

## For the items that build on it

| Item | What it finds here |
|---|---|
| L5.10 the relay | A `Mailbox` to fill with the HTTPS client; frames are already sealed. The git bundle store can serve as a drop's remote |
| L5.13 pairing | Peers' addresses for `Direct::add_peer`; the device key behind the `Signer` and the link key; `lease::trust` |
| L5.14 the phone | The same sealed frames through the relay; the phone opens them as `seal::open` does and checks batches as `stream::accept` does |
| L5.18 device removal | `lease::remove_device` already stops a device's frames both ways; `transport::forget` drops its view |
| L5.19 Coordination and Devices | `TransportStatus` for SY-71; X15c's relay capture can reuse the LS12 test's approach |
