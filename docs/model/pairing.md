# Pairing

How a phone or another desktop joins your devices: Stage L item L5.13, plan 18 §6.5 "Sign-in: the
phone is a paired device". There is no account and no password. Identity is device keys.

Code: `sy_hub::pair` (the protocol), `sy_hub::roster` (who is trusted, and for what),
`sy_hub::device_key` (this machine's key), `sy_service::pairing` (the API), screen SY-73 in
`app/src/places/devices/`, and the phone's side in `pwa/src/pair/`.

## The steps

1. **The desktop makes a code.** Only a desktop does (LS13). It shows a QR code and, under it, an
   eight-character code such as `7KQM-4XPD`. Both work once and expire in 120 seconds.
2. **The phone answers.** Scanning the QR opens the phone web app at `<relay>/pair#1.<payload>`. The
   payload holds the relay address, a one-time id, the desktop's temporary key and a secret. It sits
   after `#`, so the relay serving the page never receives it. With no camera, the person types the
   code on the phone instead.
3. **Both show four words.** The person compares them and chooses **Matches** on the desktop.
4. **The desktop signs the phone in** with a scoped key: it may see sessions and approve, nothing
   else. It never gets the desktop's key, or anyone's private key.
5. **The phone saves a passkey.** Later visits are one Face ID or fingerprint touch.
6. **Every other desktop is told,** and can undo the join for 24 hours.

## The protocol

| Piece | What it is |
|---|---|
| Key exchange | X25519 between two temporary keys, one per side |
| Keys | HKDF-SHA256, with the secret as salt, bound to the id and both temporary keys |
| Sealing | AES-256-GCM. The joining device's first message is sealed, so a relay without the secret can't read it or stand in the middle |
| Typed code | PBKDF2-SHA256, 100,000 rounds, makes a mailbox id and a secret from the eight characters. The relay sees the id but can't work the code out from it in two minutes. The desktop leaves its temporary key there, sealed with that secret |
| Safety phrase | Four words, one per byte, from a list of 256 (`crates/sy-hub/src/pair/words.txt`) |
| Messages | Through the relay's meeting place ([relay.md](relay.md#pairings-meeting-place-l513)): `pair-<id>-d` to the desktop, `pair-<id>-p` to the joining device. The relay keeps only sealed bytes, for 10 minutes |

The browser has no XChaCha20, so pairing uses what WebCrypto has. The phone's code mirrors the
desktop's function by function. A shared test vector (`pwa/src/pair/vector.json`, written by
sy-hub's tests with `SY_WRITE_VECTOR=1`) keeps them byte for byte the same.

## What is refused (X15b)

- **A replayed QR or code.** The first valid answer uses the code up. Any later answer, a recorded
  one sent again or a second device scanning the same QR, is refused.
- **An expired one.** An answer read more than 120 seconds after the code was made is refused, and
  so is one when the clock can't be read as one boot. After the words show, "Matches" must come
  within 5 minutes.
- **Another code's answer.** It doesn't open, and is listed as refused.
- **A removed device's leases.** Undoing a join removes the device: its key stops being trusted and
  the key epoch goes up by one. A signed note tells the other desktops, which do the same, so its
  leases are refused by epoch everywhere.

## Scopes (LS14)

| Scope | Who | May |
|---|---|---|
| `full` | A desktop | Everything: hold leases, send its event stream, add devices |
| `phone` | A phone | See sessions, approve or decline. Nothing else |

`lease::receive` and `stream::accept` refuse a phone's key. The transport never sends a phone hub
frames. `roster::allows(store, key, Ability::Approve)` is what the phone's approvals (L5.14) check.

## The roster

Each trusted key is a row in `lease_keys` (schema step 7 adds its scope, name, a phone's X25519 key
and the signed entry). An entry is signed by the desktop that added the device. A desktop that joins
gets entries for every trusted device, vouched for by the desktop that added it, and takes the
fleet's key epoch.

Every frame between desktops carries the roster notes its sender issued in the last week: joins and
removals. Each desktop lists a join with its 24-hour undo (`roster::joins`).

## Desktop to desktop

The Windows PC joins the same way: it answers with its own hub's device id and device key, and gets
the `full` scope. `pair::hub_hello` and `pair::take_welcome` are its side.

The pairing desktop also hands on its relay link (`relay-link.json`, L5.11: addresses, the relay's
workspace and identity, no secret) inside the sealed welcome (`Offer::with_relay_link`). The PC saves
it with `sy_relay::link::adopt` and signs in to the same relay by itself.

## What it writes

Only hub state: rows in `hub.sqlite` and the `device-key` file. Pairing writes nothing to the
workspace, so it makes no proposal (L1.5).

## From the interim key

Before pairing, each hub signed with `lease-key.interim` (L5.4), with the id `<device>-interim`.
The first load moves that seed into `device-key`, so the key stays the same, and renames its roster
row to `<device>-<8 hex digits>`. Nothing trusted the interim key on other machines except by hand.

## Passkeys

The passkey lives on the phone (`pwa/src/pair/passkey.ts`). Where the passkey supports WebAuthn's
PRF extension, the phone's keys are stored sealed with a key made from it. Where it doesn't, they
are stored as keys the page can't read out, and the app asks for a passkey touch first. Tests use a
fake authenticator; a real passkey needs a real device.

## Still to come

- **Choosing the relay** (L5.11, Settings): it calls `sy_service::pairing::set_relay` with the
  relay's address and a `sy_relay::client::PairBox`, and admits each paired device to the relay
  workspace (`Client::admit`, as `relay/tests/pair.rs` does). Until then `pair_start` says no relay
  is set up.
- **The phone app** (L5.14): built; see [phone.md](phone.md). Approvals are checked with `roster::allows`.
- **Device removal** (L5.18): built; see [device-removal.md](device-removal.md). Removal works at
  any time, and a desktop removed and paired again comes back with a new key.
- **The fleet key** now exists: the recovery kit seeds it (L5.15, [recovery-kit.md](recovery-kit.md)).
  It vouches for a desktop restored from the kit, and a `Fleet` roster note tells every desktop.
- **The fallback sign-in page** (L5.16): a device that isn't paired shows a sign-in request, and a
  desktop answers it with `Offer::answering`, then the words as above ([sign-in.md](sign-in.md)).
