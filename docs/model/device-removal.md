# Device removal

Taking a phone or a desktop off your devices, at any time, from any desktop: Stage L item L5.18,
plan 18 §6.5, security review LS10 and LS14, exit test X15b. The 24-hour undo of a join
([pairing.md](pairing.md)) is the early form of the same thing.

Code: `sy_hub::removal` (the steps), `sy_hub::roster` (the removal note), `sy_hub::lease::remove_keys`
(the epoch and the leases), `sy_hub::device_key` (a new key for pairing again), `sy_hub::kit::revouch`
(the fleet key), `sy_service::pairing` (`device_remove`, `devices`) and screen SY-70 in
`app/src/places/devices/DevicesListView.tsx` (`/devices`).

## What removal does

1. **Revokes it here.** Its keys stop being trusted. The key epoch goes up by one. Its live leases
   are dropped. Any lease it signed, old or new, is refused by epoch (LS10, X15b). Its sync cursors
   and read view are forgotten.
2. **Tells every other desktop.** A removal note, signed by this desktop's key, names the keys it
   removes and the new epoch. Every frame carries it for a week. Each desktop that applies it does
   step 1 too, so the device's leases are dropped and refused everywhere.
3. **Revokes it at the relay.** `Client::remove` takes it out of the relay workspace, with its
   mailbox, its bundles both ways (its recovery-kit backup is one) and its push subscription. If no
   relay is set up, or it can't be reached, the device waits in a list (`removal::pending_relay`).
   `removal::retry_relay` works through the list; the service tries it on every `devices` call once
   a relay client is set (`pairing::set_revoker`).
4. **Re-wraps under the fleet key.** The desktop holding the recovery kit renews the fleet key's
   vouches for the desktops that stay (`kit::revouch`). The key and its generation stay the same,
   so the printed kit keeps working. The removed desktop is no longer vouched for, so it can't make
   a backup the kit would restore. A desktop without the kit leaves this to the one with it, which
   does it when the note arrives. The next kit vouches only for the remaining desktops anyway.

`removal::remove` returns what happened at each step (`DeviceRemoved`): the keys, the new epoch,
the relay (`revoked`, `not-there` or `pending`) and the fleet key (`no-kit`, `revouched`,
`held-elsewhere` or `new-kit-needed`).

## When the removed desktop held the kit

The desktop that made the kit keeps its seed. If that desktop is removed, it could still use the
kit. Removal says `new-kit-needed`, and the screen asks for a new kit. "Make a new kit" (SY-74)
retires the old one everywhere and at the relay.

## Undone only by pairing again

A removed key is never trusted again, on any desktop. The device comes back only by pairing, with a
new key:

- **A desktop.** When a hub that already knows other devices answers a pairing code
  (`pair::hub_hello`), it makes a new key in `device-key.next` and sends that. When the welcome
  comes (`pair::take_welcome`), the new key replaces the old one (`device_key::adopt_next`): the
  old key's row stops being trusted here, and the leases it signed are let go. A pairing that fails
  leaves the old key in place. A desktop pairing for the first time keeps its key.
- **A phone.** The phone web app makes new keys each time it pairs, under a new device id.
- **The old key offered again** is refused on the pairing desktop. The joining side is told no
  (a declined welcome), so it doesn't wait.

A removal note names keys, not just a device. So a late copy of an old note leaves the new key
alone, and the removed desktop shrugs off a note about its old key. Notes go out in the order they
were issued, so a removal reaches each desktop before the join that follows it.

## Who may remove

Any desktop (a `full` key), at any time. Not a phone. Not this machine itself: remove it from
another desktop.

## What it writes

Hub state only: `lease_keys`, `joins`, `roster_notes`, `fleet_keys`, and the waiting list in
`meta` (`relay-revoke-pending`). No schema step. Nothing in the workspace, so no proposal.

## Screen SY-70

The table lists each trusted device once, by name, with its last sync (from the transport), its key
in words ("Device key", or "Phone key, limited") and a state word. Choosing a row opens its details:
kind, when and by whom it was paired, its key's fingerprint and scope, and what it can do. Removal
is explained before its button, then confirmed. "Pair a device" opens SY-73 (`/devices?view=pair`).

## Still to settle

- **The relay client in the service.** Whoever wires the relay into the service (L5.11's Settings)
  calls `pairing::set_revoker` with the relay's `Client`, beside `set_relay`. Until then removals
  wait in the list. When a removed device is paired again, its relay admission must remove the old
  admission first (the relay keeps one key per device).
- **A phone's last sync.** The table shows "Not yet" for phones: the transport tracks desktops
  only. L5.19 can read the phone's last view from `phone_sent`.
- **Kind.** The details say Desktop or Phone. The model and system ("MacBook Pro · macOS 26") need
  the device to report them at pairing.
