# The phone

The phone web app shows your live sessions and lets you approve or decline what waits on you.
It is a viewer and an approver, never a copy of the workspace.
This is Stage L item L5.14 ([plan 18 §6.5 "The phone surface"](../plan/18-workspace-layers.md#65-sync-across-devices-the-phone-and-sign-in-d254); security review LS12, LS14, LS15; exit test X15a).

Code: `sy_hub::phone` (the hub's side), the transport's phone round (`sy_hub::transport`), and `pwa/` (the app: `src/phone/` for its cryptography and view, `src/app/` for its screens, `public/sw.js` for alerts).
Pairing comes first: [pairing.md](pairing.md).

## What the phone gets

Each desktop sends each paired phone one frame when something changed, and at least every 10 minutes:

| Part | What it is |
|---|---|
| `batch` | The desktop's signed event batch after what the phone has read, with the persona walls applied first. The phone checks it as `stream::accept` does |
| `sessions` | Live sessions, and those that ended in the last day: app, title, project, state, what each claimed |
| `asks` | What waits on the person, each with a one-time value and a deadline |
| `devices` | The devices the desktop trusts, and when it last heard from each |
| `roster` | Every trusted device's signed entry, so the phone can trust a desktop that joined after it did |

The frame is sealed for the phone's own X25519 key with the transport's box ([transport.md](transport.md)), and it goes **only by the relay**: never the local network, never a git remote.
The relay sees which device it is for and how large it is. Nothing else.
The browser has no XChaCha20, so the phone uses `@noble/ciphers` for that one cipher, and WebCrypto for the rest.
A shared test vector (`pwa/src/phone/vector.json`, written by sy-hub's tests with `SY_WRITE_VECTOR=1`) keeps the two sides byte for byte the same.

What the phone opens stays in its memory. Between visits it keeps only how far it has read each desktop, who it trusts, and its keys behind the passkey.

## Asks and decisions (LS15)

A source of asks calls `phone::offer` with a title, a summary in plain words, an optional diff, and how long it may wait (at most 24 hours).
Each join within its 24-hour undo is also an ask, of kind `undo-join`.

The phone answers with a decision signed by its own ed25519 key:

```
["sy-phone-decision-v1", v, hub, ask, nonce, verdict, device, key, at]
```

The hub that asked counts it only when all of these hold. Otherwise it refuses it, and nothing changes:

| Check | Refused as |
|---|---|
| It is for this hub | another hub |
| The key is trusted, for that device, and not removed | isn't trusted |
| The key may approve (`roster::allows(.., Ability::Approve)`) | may not approve |
| It is signed, and the signature matches | isn't signed / doesn't match |
| The one-time value is the ask's | the one-time value doesn't match |
| The ask still waits | decided already (reused) |
| This hub's clock is not past the deadline | too late (the ask becomes `expired`) |

`phone::outcome(store, id)` tells the source how its ask ended: `waiting`, `approved`, `declined` or `expired`.
Approving an `undo-join` runs `roster::undo`, so the phone never holds a key that may add or remove devices.

## Alerts

A frame that carries a new ask goes with `?notify=approval` on the relay (`Link::send_notify`, `Mailbox::put_notify`).
The push says only the kind and a count, encrypted for the browser. The lock screen shows "1 approval waiting".
Details open in the app after Face ID.
"Details on the lock screen" (Alerts) adds the newest waiting title, which the app stored on the phone after its last unlock. It is off by default.

On iPhone, push works only for an app added to the Home Screen.

## The app

| Screen | Figma | What it shows |
|---|---|---|
| SY-P3 Home | 8:4720 | The one Needs You block, live sessions, sync |
| SY-P4 Sessions | 8:4986 | Live or ended today, by machine |
| SY-P5 Approval detail | 8:6988 | What it does, the diff, who asked, when it runs out. Approve asks for its own Face ID |
| SY-P6 Alerts | 8:7068 | What asks something of you, and the lock-screen switch |
| SY-P7 Devices | 8:7164 | Each device and its last sync; a join's undo |
| SY-S08 to S11 | page 10 | Scrolled (the frame's own), the status-strip sheet, offline, locked |

- **Locked** until one passkey touch opens the device keys. It locks again after 5 minutes away.
- **Offline**: the relay can't be reached. Home shows what it knew and when; nothing is approved.
- **Not built, on purpose:** the frames' search and chat buttons (nothing to open on a phone), and Resume, Hand off and Pause (the phone's key may only see and approve, LS14). Pause shows, switched off.
- `npm run dev`, then `/?demo`, `/?demo=offline` or `/?demo=locked`, shows the screens with data like the designs'. It is left out of a build.

## The relay serves it

`sy-relay --pwa pwa/dist` (or `SY_RELAY_PWA`) serves the built app at every path outside `/v1/`, so a scanned QR opens it from the relay.
Paths with no extension get `index.html`. Hidden files, `..` and unknown file kinds get 404.

## Still to come

- **Sources of asks.** L5.19 offers each proposal waiting for review, once; an approved one is applied as the app's Apply would. The gateway's ask-first calls are still answered only in the app (LS2) ([coordination-and-devices.md](../stage-l/coordination-and-devices.md)).
- **Admitting the phone to the relay.** Built in L5.19: each round admits every paired device, phones included.
- **Device checks** on a real iPhone: see the PR.
