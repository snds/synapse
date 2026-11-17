# The Coordination and Devices places, and sync wired in

This is Stage L item L5.19 ([STAGE-L.md](STAGE-L.md); screens SY-60 to SY-74; security review LS11, LS12, LS19 and the review's close).
It builds the Coordination place, finishes the Devices place, and connects the parts L5.1 to L5.18 left unwired.

## The Coordination place (`/coordination`)

It sits in the sidebar under Work.
Its two views are live sessions and claims; the collision, the handoff and the family tree open from them.

| Screen | Address | What it shows | Service method |
|---|---|---|---|
| SY-60 Live sessions | `/coordination` | Every live session, grouped by machine. Each row says Enforced or Advised (D266) and a state word. A paused write leads as the one Needs You block | `coord_sessions` |
| SY-61 Claims and leases | `?view=claims` | Every live lease and claim, with time left, who may write and a state word; filter chips by kind. A contested pair leads as Needs You | `coord_claims` |
| SY-62 Collision | `?view=collision&session=…&path=…` | Both sessions' scores, factor by factor, the result, and the exact words the waiting agent hears. "Let … go first" puts that session first (`session_pin`) | `coord_collision` |
| SY-63 Handoff | `?view=handoff&session=…` | For a live session: the "Hand to" chips (live apps on any machine) and the next action. Sending offers the handoff; its live leases are kept for the next session and the baton's change waits as a proposal. Once offered: the baton, the prompt to paste, the notice, and Cancel | `coord_handoffs`, `handoff_offer`, `handoff_cancel` |
| SY-64 Family tree | `?view=family&project=…` | One project's sessions, top to bottom, each edge labelled with what passed; the chosen session's details beside it | `coord_family` |

Where the data comes from:

- **This machine's sessions** come from the hub's registry. **Another desktop's** come from its event stream as this hub has read it: a session is live from its `begin` until its `end` or `lost`. Only its start is known, so it shows as Live.
- **The words an agent hears** come from `sy_hub::contend::advised_warning` and `enforced_stop`. The hooks use the same functions, so the screen and the agent never disagree.
- **The score has no number.** The design shows a score out of 100. The hub's score is a list of factors, and the first that differs decides. The screen shows the factors and the result.

## The Devices place (`/devices`)

The list, sync and the home server are its three views; pairing and the recovery kit open from the list.

| Screen | Address | New in L5.19 |
|---|---|---|
| SY-70 Devices | `/devices` | A phone's last sync (when this desktop last sent it its view). A sign-in request from the fallback page waits here as Needs You; "Check the words" answers it (`pair_answer`) and opens SY-73 |
| SY-71 Sync and transport | `?view=sync` | The routes in order with a state word each, the relay choice (hosted or your server), the git bundle switch, and what the relay sees, from its own `/v1/about` (LS19) |
| SY-72 Home server | `?view=server` | The one ready update as Needs You (Restart to update), the apps the container updates, Roll back and Check for updates per app, and the relay's status line |
| SY-73 Pair a phone | `?view=pair` | A field to paste a sign-in link. "Matches" asks Lockdown's second approval first, when Lockdown gives one |

Linking stays invisible unless security needs it (D270).
The relay's status is one quiet line.
A field to paste the server's address and link code appears only when the relay needs a code, changed, or several answered.

## Sync, wired in (`sy_service::sync`)

Every 30 seconds the service runs one round, once a relay is linked:

1. **Sign in** with the device key (`sy_relay::link::sign_in`). Nothing is asked of the person.
2. **Wire pairing and removal** through that relay (`pairing::set_relay`, `pairing::set_revoker`). A pairing hands the joining desktop this relay link.
3. **Admit every paired device** to the relay workspace, phones included. A device paired again with a new key has its old admission removed first.
4. **Sync** one transport round over the relay, walled by the access policy (`transport::walls`, D15). Phones get their views in the same round.
5. **Offer waiting proposals to the phone** (`phone::offer`), once each. A proposal the phone approves is applied, as the app's Apply would apply it.
6. **The recovery kit:** phones restoring from it are admitted (`recover::serve_phones`); a backup is left for it every 6 hours (`recover::backup`). A new kit is enrolled on the relay as soon as it is made (`recover::enroll`).
7. **Read** what the relay holds, its sign-in requests, and (on a home server) the app updates, for the screens.

The screens read the last round's snapshot, so they never wait on the network.

New service methods: `relay_state`, `relay_choose`, `relay_forget`, `relay_bundles`, `transport_status`, `server_check`, `server_update`, `server_rollback`, and the `coord_*` and `handoff_*` methods above.
The app's shell adds `pw_second_approval`.

## Tests

- `cargo test -p sy-service coordination::` — sessions by machine with enforced and advised, a paused write's scores and exact words, putting a session first, lease time left, a handoff from the screen, the family tree.
- `cargo test -p sy-service sync::` — admission (new and changed keys), the snapshot with no relay and with a saved link, a proposal offered to a phone once.
- `cargo test -p sy-service --test relay_wiring` — a home relay on loopback: linked with its code, a round admits the paired phone, pairing goes through it, forgetting it stops that. It opens sockets, so run it outside the sandbox.
- `npm test` in `app/` — the Coordination and Devices words, routes and the second approval's rule.

## Not done here

- **The direct route and iroh.** The service runs only the relay route. The local-network route needs peers' addresses exchanged at pairing, and iroh is a seam (transport.md). SY-71 shows both as Off until then.
- **A git remote as a route.** The git drop needs a remote setting; there is none yet.
- **Synapse's hosted relay address.** It isn't settled, so "Switch to hosted" works only when `SY_HOSTED_RELAY` names one.
- **Ask-first calls on the phone.** Only proposals are offered. An ask-first call is answered only by the app (LS2); letting the phone answer one needs the access process to accept it.
- **"Hand to" apps that aren't running.** The chips list live sessions only; apps wired by `sy setup` with no session yet aren't offered.
- **A visual check** of the new screens in a browser, and the accessibility walk (`npm run a11y`), which needs Chrome.
