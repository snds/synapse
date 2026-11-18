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
sy-relay --listen 0.0.0.0:18787 --data /data            # hosted
sy-relay --listen 0.0.0.0:18787 --data /data --home     # your own server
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

## Pairing's meeting place (L5.13)

A device that is pairing has no key the relay knows yet, so its messages can't use the signed mailboxes.
They go to a meeting place instead ([pairing.md](pairing.md)):

| Call | What it does |
|---|---|
| `POST /v1/pair/<name>` | Leaves one pairing message under `<name>` (`pair-<22 base64url>-d` or `-p`) |
| `POST /v1/pair/<name>/take` | Takes the messages waiting under `<name>`, as a list of base64 strings |

- No signature: the names come from the QR's random id or from the typed code through PBKDF2, so only the two devices can work them out.
- Only pairing's sealed shapes are kept (`proto::check_pairing`): an offer, hello or welcome with a 12-byte nonce and a sealed body, a hello's 32-byte key, or a cancel. Anything else, or an extra field, is refused with 400.
- In memory only, for 10 minutes from a name's first message; at most 8 messages per name, 64 KB each, and 10,000 names at once (507 past that). The address rate limit applies.
- `client::PairBox` is the hub's `Mailbox` for it. The phone's `pwa/src/pair/mailbox.ts` calls the same two routes.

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

Pairing's messages (L5.13) cross only sealed; the pairing secret itself never does (`sy-hub` `tests::pair::ls14_no_private_key_or_secret_crosses_the_relay`). Recovery kits (L5.15) don't cross a relay yet. Persona credentials and LiteLLM keys never sync. Anything that later crosses the relay must be added to this test.

## A home relay: linking it (L5.11, D270)

A home relay belongs to one workspace: the first device to link it. Linking needs nothing from the person unless security does.

- **Its link code.** A home relay that isn't linked yet makes a link code (20 letters and digits, 100 bits) and shows it in its log. `--invite` (`SY_RELAY_INVITE`) sets your own. The code goes in `POST /v1/workspaces` as `invite`. Once linked, the code is gone.
- **No code from the local network.** For 30 minutes after it starts (`--lan-link-minutes`, 0 turns this off), a request straight from a private address may link it with no code. A request with any header a proxy or tunnel adds (`Forwarded`, `X-Forwarded-*`, `X-Real-IP`, `CF-*`, `Tailscale-*`, `Via`, …) never counts, and nor does loopback, which on a server can be a tunnel's own end.
- **Once linked**, `POST /v1/workspaces` answers 409. A new device joins by pairing with a trusted device (L5.13), which admits its key.
- **`GET /v1/link`** is the beacon: `kind`, `linked`, `nearby` (whether this request could link with no code), `relay` (its push key, which the desktop pins) and `public_url` (`--public-url`, its HTTPS address through a tunnel).
- **Plain HTTP on the local network.** A client accepts `http://` for a private address or a `.local` name, as well as loopback. Frames are sealed and requests signed, so this shows only metadata, and only to the local network.

The desktop's side is `link` in the crate:

| Call | What it does |
|---|---|
| `connect_home(hub dir, candidates, code, connect)` | The whole flow: sign in to the saved relay; else find one among the candidates and link it |
| `sign_in` | The background sign-in: the device key signs a fresh challenge. Tries each saved address, last-working first |
| `lan_sweep(my address, 18787)` | The addresses on this computer's /24 whose port opens |
| `parse_pasted` | Reads a pasted code, address, or `address#code=…` |
| `connect_hosted` | Settings' other choice: Synapse's hosted relay |
| `adopt` | Saves the link a pairing delivered (L5.13) |
| `relay_link` | The transport's relay route for the saved link |

It keeps `relay-link.json` in the hub's folder: the choice (hosted or home), addresses, the workspace id and the pinned relay identity. No secret.

| State | When | What the person sees |
|---|---|---|
| `linked` | Signed in | Nothing |
| `needs-code` | A new home relay this device can't link by itself | The link code, pasted or scanned |
| `needs-trusted-device` | The relay belongs to a workspace this device isn't in, or it was removed | A QR scan from a trusted device |
| `relay-changed` | A different relay answers at a saved address | A warning; it never signs in |
| `several` | More than one new home relay answered | A choice |
| `unreachable` | Nothing answered | The relay is offline |

A relay that moved to a new address is found again by its identity, with nothing to do.
The container and its templates are in [deploy/](../../deploy/README.md).

## For the items that build on it

| Item | What it finds here |
|---|---|
| L5.11 the home-server container | Built: the `relay` build profile, `--health`, linking above, and [deploy/](../../deploy/README.md) |
| L5.12 the update helper | Built: [server-updates.md](server-updates.md). `/v1/updates` on a home relay that has it turned on; `deploy/compose.updates.yaml` |
| L5.13 pairing | The meeting place above (`PairBox`); then `Client::create` on the first desktop (for a home relay, `link::connect_home`), then `Client::admit` with each new device's id and key. The pairing desktop passes its `relay-link.json` record in the sealed welcome (`Offer::with_relay_link`); a desktop that joins saves it with `link::adopt` (`relay/tests/pair.rs`) |
| L5.14 the phone | Built ([phone.md](phone.md)): the protocol above in WebCrypto (`pwa/src/phone/relay.ts`); `POST /v1/push` with the `PushSubscription`; `?notify=approval` from the hub through `Mailbox::put_notify`; `--pwa DIR` serves the app's build |
| L5.15 the recovery kit | The kit's fleet key is a member (`recover::enroll`); desktops leave it a `kit-backup` bundle; `recover::restore` signs in with the kit alone, reads the newest backup without deleting it (`Client::read_bundle`) and takes each sender's key from `Usage::keys` ([recovery-kit.md](recovery-kit.md)) |
| L5.18 device removal | `Client::remove` drops the device's mailbox, bundles and push subscription on the relay |
| L5.19 Coordination and Devices | Built: SY-71 shows `/v1/about` and `/v1/usage`; the service links, signs in, admits and syncs each round ([coordination-and-devices.md](../stage-l/coordination-and-devices.md)) |

## The fallback sign-in page (L5.16)

`GET /v1/signin`, single sign-on (`/v1/signin/sso/…`), the kit check (`POST /v1/signin/kit`), sign-in requests for the desktops (`POST /v1/signin/requests`, `POST /v1/signin/ask`) and the attempt limit: see [sign-in.md](sign-in.md).
