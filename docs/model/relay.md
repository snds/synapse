# The relay

The relay passes sealed messages between a person's devices when they can't reach each other directly.
It also sends Web Push to the phone and keeps sealed git bundles, so two devices that are never online together still sync.
It never sees content: everything it holds was sealed on a device for one other device.

This is Stage L item L5.10 ([plan 18 §6.5](../plan/18-workspace-layers.md#65-sync-across-devices-the-phone-and-sign-in-d254); D256, D257; security review LS12 and LS19; exit test X15c).
The code is the `sy-relay` crate in `relay/`: the server, the client that fills the hub's `Mailbox` seam ([transport.md](transport.md)), Web Push, and the `sy-relay` program.

## Two ways to run it

- **Hosted by Synapse** (D256): the default. Nothing to set up.
- **On your own server** (D258): the same program, started with `--home`. L5.11 puts it in the one home-server container.

It is one program of about 3 MB (a stripped release build) with one SQLite file.
It speaks plain HTTP. Put TLS in front of it: a tunnel (Cloudflare, Tailscale), a proxy or a load balancer.
Nothing depends on TLS for secrecy, because frames are sealed and every request is signed. TLS still hides the push addresses and who is calling.

```
sy-relay --listen 0.0.0.0:8787 --data /data            # hosted
sy-relay --listen 0.0.0.0:8787 --data /data --home     # your own server
```

Every flag has an environment variable (`SY_RELAY_LISTEN`, `SY_RELAY_DATA`, `SY_RELAY_HOME`, …), so a container needs no config file. `sy-relay --help` lists them. `GET /healthz` answers `{"ok":true}` for a container's health check.

## What it sees, and what it never sees (LS19)

`GET /v1/about` states this, and Settings shows it.

| It sees | It never sees |
|---|---|
| Which devices are in each workspace, and their public keys | What any frame or bundle says |
| Which device leaves something for which, when, and how large | Any device's private key |
| The network address each request comes from | Files, diffs, prompts, transcripts, approvals or credentials |
| A phone's push address, and how many notifications of each kind wait | |

The hosted relay is Synapse's, so Synapse can see the left column. A home relay shows it only to whoever runs the server.
The relay writes no log of requests.

## Only ciphertext

The relay refuses to keep anything that isn't a sealed frame (`proto::check_sealed`).
A frame or bundle part must be the hub's sealed `Wire` with no extra fields: the two device ids, a 32-byte key, a 24-byte nonce and a body at least as long as the cipher's tag.
Its sender must be the device that signed the request, and its receiver the mailbox it's left in.
Plain text, plain JSON, a readable body or another device's frame are refused with 400, and nothing of them is kept.

## Signing in: a device key and a fresh challenge

There is no account, password or token.

1. `POST /v1/challenge` gives a random challenge. It works once and expires in 60 seconds.
2. The device signs one request with its ed25519 device key (through the hub's `Signer`, so the key never leaves the hub). It signs:

   ```
   sy-relay-auth-v1 \0 METHOD \0 PATH?QUERY \0 WORKSPACE \0 DEVICE \0 CHALLENGE \0 hex(SHA-256(body))
   ```

3. It sends the request with `Sy-Workspace`, `Sy-Device`, `Sy-Challenge` and `Sy-Signature` (base64).

A replayed, made-up or expired challenge is refused, and so is a signature over anything else.
Only a mailbox's own device can take from it. Only a workspace's members can leave anything in it, and only for another member.
The domain prefix and the NUL bytes keep these signatures from ever reading as a lease's or a batch's.

## Workspaces and members

| Call | Who | What it does |
|---|---|---|
| `POST /v1/workspaces` | any device, signing with the key it names | Makes a workspace with that device as its first member. Can need an invite code (`--invite`). Rate-limited per address |
| `POST /v1/admit` | a member | Lets another device in: its id and public key, as pairing (L5.13) learned them. A member's key can't be swapped |
| `POST /v1/remove` | a member | Takes a device out, with its mailbox, its bundles both ways and its push subscription (L5.18) |
| `POST /v1/settings` | a member | Bundles on or off. Off drops every bundle held |
| `GET /v1/usage` | a member | What the workspace holds against its cap, and its members |

## Mailboxes

| Call | What it does |
|---|---|
| `POST /v1/mail/<to>` | Leaves a sealed frame for `<to>`. `?notify=approval` (or `session`, `message`) also pushes to `<to>`'s phone |
| `POST /v1/take` | Takes the frames waiting for the signing device, oldest first, and deletes them. `more` says some still wait |

`client::Client` is the hub's `Mailbox`: `RelayLink::new(device, RelayKind::Hosted, Box::new(client))` puts the relay in the transport's order of routes.

## Git bundles (D257)

A device leaves sealed git bundles for another, so two devices never online together still sync.

- `Client::send_bundle` seals a bundle in parts of up to 4 MB, each named `<name>.<n>`. Each part's sealed head names the bundle, its part, the count and the whole bundle's SHA-256.
- `Client::fetch_bundle` opens every part, checks they belong together and the checksum matches, then deletes them from the relay.
- A part replaces the last one with the same sender, receiver and name.
- **Off with a git remote.** A workspace with its own git remote turns bundles off (`Client::set_bundles(false)`); the relay drops what it held and refuses new ones. A relay can turn them off for everyone (`--no-bundles`).

## Caps and rates (LS19)

| Limit | Default | When it's hit |
|---|---|---|
| What one workspace holds (frames and bundles) | 256 MB | 507 |
| One frame | 8 MB (the hub's `FRAME_MAX`) | 413 |
| One bundle part | 8 MB | 413 |
| Frames waiting in one mailbox | 1,024 (the hub's `INBOX_MAX`) | 507 |
| Requests per minute, per address and per device | 600 | 429 with `Retry-After` |
| New workspaces per hour, per address | 10 | 429 |
| Frames nobody takes | deleted after 30 days | |
| Bundles | deleted after 90 days | |

Behind a tunnel, `--trust-forwarded` reads the caller's address from `CF-Connecting-IP` or `X-Forwarded-For`.

## Web Push

- The phone subscribes (`POST /v1/push`) with its browser's push subscription. The relay's VAPID public key is in `/v1/about` and `GET /v1/push/key`.
- The address must be HTTPS on a known push service: Google, Mozilla, Apple or Microsoft. So the relay can't be pointed anywhere else.
- **Only a count.** A push carries `{"v":1,"kind":"approval","count":1}`, encrypted for the browser's own key (RFC 8291, `aes128gcm`). The push service reads nothing. The phone shows "1 approval waiting" and opens the details from its sealed frames.
- Each push carries an ES256 VAPID token for that push service (RFC 8292), signed with the relay's own key. That key is made once and kept in the relay's database; it is never a device's key.
- A push service that answers 404 or 410 has dropped the subscription, so the relay forgets it. Other failures drop that one push; the next carries the count again.

## X15c: the capture test

`relay/tests/x15c.rs` puts a capture in front of the relay and another in front of a fake push service, each keeping every byte both ways.
Two desktops and a phone then sync through the relay: a session, claim and lease named for a canary through the real transport, a transcript frame, an approval with a push, and a git bundle whose file, diff and commit message carry the canary (uncompressed, so it would show).

No capture and nothing on the relay's disk holds the canary, the session id, a frame's field names, the transcript, the approval, the bundle's text or any device's private key, in the clear, in hex or in base64 at any alignment.
The test first checks that its scanner does find each of these when they are there.
Each device still opens what was meant for it.

Pairing secrets (L5.13) and recovery kits (L5.15) don't cross a relay yet. Persona credentials and LiteLLM keys never sync. Anything that later crosses the relay must be added to this test.

## For the items that build on it

| Item | What it finds here |
|---|---|
| L5.11 the home-server container | The `sy-relay` program, its flags and environment variables, `/healthz`, and `--home`. For a small image, build with `strip`, `lto` and `opt-level = "s"` (about 3 MB) |
| L5.13 pairing | `Client::create` on the first desktop, then `Client::admit` with each new device's id and key |
| L5.14 the phone | The protocol above, done with WebCrypto (Ed25519 for signing in); `POST /v1/push` with the `PushSubscription`; `?notify=approval` on the desktop's side; `push::decrypt` is the reference for reading a push |
| L5.18 device removal | `Client::remove` drops the device's mailbox, bundles and push subscription on the relay |
| L5.19 Coordination and Devices | `/v1/about` and `/v1/usage` for what the relay sees and holds |
