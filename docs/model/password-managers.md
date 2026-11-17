# Password managers

Synapse can keep a copy of the recovery kit in a password manager: Stage L item L5.17, plan 18
§6.5, decisions D254 and D259. The printed kit still counts most. A manager's copy is extra, never
instead of it.

Code: `app/src-tauri/src/pwmanagers/` (the hand-offs), `app/src/lib/pwmanagers.ts` (the page's
client) and screen SY-74, `app/src/places/devices/RecoveryView.tsx`.

## What each manager gets

| Manager | Passkey | Recovery kit | Second approval for a new device |
|---|---|---|---|
| Any passkey provider (Apple, Google, 1Password, Bitwarden, Proton, KeePassXC, Lockdown) | Yes, with no code: the operating system offers it | No | No |
| 1Password | Yes | Saved through `op` | No |
| Bitwarden or Vaultwarden | Yes | Saved through `bw` | No |
| Lockdown | Yes | Kept over a local channel (not built yet: see below) | Yes, optional (not built yet) |

## How a save works

1. The screen asks the shell which managers are here (`pw_managers`). This changes nothing: the
   shell looks for the program, then runs `op account list` or `bw status`.
2. The person clicks "Save to 1Password" or "Save to Bitwarden". The page sends only the manager's
   name and the workspace's name (`pw_save`).
3. The shell asks the service for the kit (`recovery_words`). The lock gates that method, so a
   locked service refuses.
4. The shell starts `op item create --format json` or `bw create item --nointeraction`. It writes
   the item into the program's standard input and closes it.
5. When the program succeeds, the shell records the copy (`recovery_copy` with `one-password` or
   `bitwarden`). The page gets back the kit's state, never the kit.

The saved item is a secure note called "Synapse recovery kit · *workspace*". The 24 words and the
restore link are in concealed (1Password) or hidden (Bitwarden) fields. The fleet key's id is in a
plain field. Bitwarden's item asks for the master password again before it shows them.

## Where the kit never goes

The kit is a secret. On this path it is:

- never on a command line (so never in a process listing);
- never in an environment variable;
- never in a log, a file or a temporary file;
- never in an error: a manager's error that repeats the kit is replaced by a plain sentence;
- never in the window.

The program's output, which can repeat the item, goes nowhere. In memory the kit lives in a type that
prints only its fleet id and wipes itself when dropped.

The tests prove this with a canary kit and fake `op` and `bw` programs that record their arguments
and environment. After each run, the canary is only in what the fake read from its input
(`pwmanagers::tests`). The tests never run a real manager or touch a real vault.

## States the screen shows

| State | Meaning | Button |
|---|---|---|
| `ready` | Installed and ready | Works |
| `locked` | Bitwarden is locked | Works; a click says "Bitwarden is locked." |
| `signed-out` | No account signed in | Works; the manager's own message says what to do |
| `unavailable` | Lockdown is installed but has no local channel yet | Off |
| `missing` | Not installed | Off |

`bw` must already be unlocked in a way the app can see. An app opened from the Finder doesn't get
the `BW_SESSION` from a terminal, so today Bitwarden usually reads as locked. See "Still to settle".

## Lockdown's local channel

Lockdown doesn't expose a local channel yet, and its repository isn't on this machine. So the client
is built against a trait, `pwmanagers::lockdown::LockdownChannel`, with a fake (`Fake`). The real
channel, `NotYet`, says only whether the Lockdown app is installed. Until the channel exists,
Lockdown reads as `unavailable` and nothing is sent to it.

**What Lockdown must expose for Synapse:**

1. **A local channel** that only this user can open: a Unix socket in Lockdown's data folder on Mac
   and Linux, a named pipe on Windows. The `ecosystem-identity` crate's handshake fits: each side
   checks the other's signed program, and a six-digit code confirms the first connection.
2. **Framing:** length-prefixed JSON messages. Lockdown never logs a message body.
3. **`hello`** → `{version, unlocked, offers}`, where `offers` lists `keep-kit` and
   `approve-device`. Read-only, with no prompt.
4. **`kit.keep`** `{workspace, title, note, words, link, fleet}` → `{kept: true}`. Lockdown keeps
   one kit per workspace and replaces the old one. The kit is also the fleet key's backup, because
   the fleet key is made from it; one item serves both.
5. **`device.approve`** `{workspace, device, kind, phrase}` → `approved` or `refused`. Lockdown asks
   the person behind its own unlock (Touch ID or Windows Hello) and shows the safety phrase to
   compare. No answer counts as `refused`.

**The second approval** (`lockdown::second_approval`) is optional. If Lockdown isn't there or
doesn't offer it, pairing goes ahead on its own approval (`not-asked`). If Lockdown offers it and
says no, or doesn't answer, the new device doesn't join. L5.19 asks it when the person chooses
"Matches" on SY-73 (the shell's `pw_second_approval`); it answers `not-asked` until Lockdown's real
channel exists ([coordination-and-devices.md](../stage-l/coordination-and-devices.md)).

## Still to settle

- **Bitwarden's unlock.** The choices are to use `bw serve` (Bitwarden's local web API, started by
  the person while unlocked), to ask the access process to hold a `bw` session, or to keep the
  current "unlock it first" answer.
- **Which 1Password vault.** `op` uses the account's default vault. A vault picker would need a
  read-only `op vault list`.
- **A Lockdown button on SY-74.** The design has no "Save to Lockdown" action, only Lockdown's row.
  When the channel lands, the screen needs one, or a save when the kit is made.
- **Making a new kit** doesn't remove the old copy from 1Password or Bitwarden. The old copy stops
  working, and the screen asks for new copies.
