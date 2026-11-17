# The recovery kit

The recovery kit is the last way back into your workspace when every device and every password
manager is lost: Stage L item L5.15, plan 18 §6.5, decision D259. Everyone gets one. A password
manager may keep a copy too, but never instead of it.

Code: `sy_hub::kit` (the kit and the fleet key), `sy_relay::recover` (the kit on the relay, and a
restore), `sy_service::recovery` (the API), screen SY-74 in `app/src/places/devices/`
(`/devices?view=recovery`), and the phone's side, SY-P8, in `pwa/src/restore/` and
`pwa/src/pages/Restore.tsx` (`<relay>/restore`).

## What a kit is

- **24 words and a QR code.** The words are 22 random bytes (176 bits) and a 2-byte checksum, one
  word per byte, from the same 256-word list as pairing's safety phrase. A typo or two swapped words
  fail the checksum, and a word that isn't on the list is named by its position.
- **The QR is a link** to the phone's restore page: `<relay>/restore#1.<kit>.<relay workspace>`.
  The kit sits after `#`, so the relay that serves the page never receives it.
- **The printed page** holds the QR, the 24 words, the workspace's name, the relay's address and
  its workspace id. The app makes it; the service opens it in the system browser to print or save
  as PDF, and deletes that copy after ten minutes. "Save as file" writes it to Downloads. Nothing is
  uploaded.

## The fleet key

L5.13 left no fleet key: roster entries were signed by the pairing desktop's device key. The kit
now seeds one.

| | |
|---|---|
| What it is | An ed25519 key made from the kit by HKDF-SHA256. Its device id is `fleet-<8 hex>` |
| Where it lives | The seed is in a private file, `fleet-kit` (mode 0600), on the desktop that made the kit, or the one restored from it. Every other desktop knows only the public key |
| How desktops learn it | A `Fleet` roster note, signed by the desktop that made the kit and by the fleet key itself. It carries the fleet key's vouch for each desktop |
| What it signs | A desktop restored from the kit (its roster entry), and each desktop's vouch |
| On the relay | It is a member of the relay workspace, so a device with only the kit can sign in |

## A new kit retires the old one (LS17)

Settings → "Make a new kit" (`recovery_make`) makes a fresh seed with the next generation number.

- Every desktop marks the old fleet key retired when the note arrives. A restore signed by a
  retired key is refused.
- On the relay, `recover::enroll` admits the new fleet member and removes the old one, with the
  bundles left for it. The old kit then fails at sign-in.
- The old kit's restore box for phones is no longer read.
- Copies of the old kit stop counting: the screen asks for a printed or saved copy again.

## Restoring

**A desktop** (X15f): `recover::restore` signs in to the relay as the fleet key, admits this
device's new key, and gets the workspace back:

- from the newest backup on the relay: a git bundle each desktop leaves for the fleet key
  (`recover::backup`, bundle `kit-backup`), sealed for it. Each backup carries the kit's vouch for
  the desktop that made it, so a relay can't slip in a workspace of its own; or
- from the workspace's own git remote, which the person's git sign-in reaches.

It then takes the kit in (`kit::adopt`): the fleet key signs this desktop's roster entry, and the
seed is kept, so this desktop can show the kit and answer a phone's restore.

**A phone** scans the kit's QR (or types the words, or opens the saved file). It leaves a hello
sealed with a key from the kit in the relay's pairing meeting place. The desktop that holds the kit
answers it as pairing does: a `phone`-scope entry, then a passkey on the phone. The words never
leave the phone; only what they seal does.

## Every device is told (LS17)

A restore is recorded as a join, so every desktop lists it with the 24-hour undo. Desktops still
around don't know the restored device's key yet, so it tells them in a frame sealed by the fleet
key, which they do know (`kit::announce`). The transport opens such a frame with the live fleet
key and applies its notes; a frame from any other kit is refused. The restored device also leaves
one in a lost device's mailbox, in case it turns up.

## What it writes

Hub state only: `fleet_keys` and `kit_copies` (schema step 9), the `fleet-kit` file and roster
notes. A restore clones the workspace into an empty folder the person chose. Nothing writes an
existing workspace, so there is no proposal.

## For the items that build on it

| Item | What it finds here |
|---|---|
| L5.16 the fallback sign-in page | Built: its "recovery kit" button opens `/restore`, which now checks the kit with the relay first, so a retired kit is refused at once ([sign-in.md](sign-in.md)) |
| L5.17 password managers | `recovery_words` gives the words and link to hand to Lockdown, `op` or `bw`; `recovery_copy` with `lockdown`, `one-password` or `bitwarden` records the copy. The SY-74 buttons wait for it |
| L5.18 device removal | Removal re-wraps under the fleet key: the next kit vouches only for the desktops that stay (`kit::make` vouches for every trusted desktop), and `Client::remove` drops a removed desktop's backups on the relay. Rotating a device key keeps the fleet key; rotating the fleet key is "Make a new kit". A desktop removed and restored from the kit comes back as a new device. Built: `kit::revouch` renews the vouches for the desktops that stay ([device-removal.md](device-removal.md)) |
| L5.19 the Devices place | `recovery_state` for the fleet key line on SY-70 ("On Voyager-2. Backups in Lockdown and your recovery kit") |
| Whoever wires the relay into the service | After `recovery_make`, call `recover::enroll` with the new fleet key and `Made::retired`; call `recover::backup` on the sync cadence; with the relay's `Client`, `recover::serve_phones` admits restored phones. Until then `recovery_state` answers phones through the pairing mailbox, but can't admit them to the relay |
| L5.19 | Built: `recovery_make` enrolls the new kit on the relay; each sync round serves restored phones and leaves a backup every 6 hours ([coordination-and-devices.md](../stage-l/coordination-and-devices.md)) |

L5.17 is built: [password-managers.md](password-managers.md).

## Still to settle

- **The seed's home.** It is a 0600 file beside the device key, as `device-key` is. Moving both
  into the system keychain, behind the lock's Touch ID, waits for the lock's provider (Stage 2
  item 14).
- **Touch ID before showing the words.** The methods are refused while the service is locked;
  a fresh Touch ID prompt for the words alone comes with the lock's provider.
- **Printing in the app's own window.** The page opens in the system browser, whose print dialog
  works everywhere. A device check on Sean's Mac and Windows PC confirms the printed page scans.
