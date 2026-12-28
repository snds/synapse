# Secure storage on the Mac: the first run

_Stage 4, item 6 ([STAGE-4.md §6](STAGE-4.md#6-secure-storage), [D203](../plan/decisions.md#d203)).
These steps run on your Mac, once, outside any agent's sandbox. About 15 minutes._

**What you get:** the access process keeps tokens across restarts. They are sealed in a file per
identity class. Each class's key is wrapped by a Secure Enclave key and kept in the data protection
keychain, in the access process's own group. No other program can see those items, not even
`security` (SP3b). Until you do this, the access process still works, and it says that tokens are
held in memory only.

**Why a bundle:** the keychain group and a Secure Enclave key kept in the keychain both need
entitlements. Only a provisioning profile grants them, and only an app bundle carries a profile. A
bare `sy-access` gets `-34018`, and `sy-access status` says so.

## 1. Make the profile in Xcode (once, then again when it runs out)

1. Xcode → File → New → Project → **macOS → App** → Next.
   - Product Name: anything, for example `Access`. Team: your **Personal Team**.
   - Interface SwiftUI, Language Swift, Testing None, Storage None. Save it outside the repo.
2. Select the target → **Signing & Capabilities**. Leave "Automatically manage signing" on. Set
   **Bundle Identifier** to `design.snds.sy.access`.
3. Click **+ Capability** and add **Keychain Sharing**. Without a capability that needs one, Xcode
   makes no profile for macOS: the macOS section reads "Provisioning Profile: None Required", and
   `bundle-access.py` finds nothing. With it, that line reads "Xcode Managed Profile".
4. Build once with ⌘B (destination: My Mac). Xcode makes a profile named "Mac Team Provisioning Profile:
   design.snds.sy.access" and saves it in `~/Library/Developer/Xcode/UserData/Provisioning Profiles/`.
5. Keep the project. Free-team profiles last about a week. When one runs out, macOS won't start the
   bundle, and every door hands out nothing and says why (S12). Open this project, build it again,
   then repeat step 2 below. Or let the renewal check do it (below, "Renewing by itself").

## 2. Build and sign the bundle

From the repo, in your own terminal:

```bash
cargo build --release -p sy-access
python3 scripts/bundle-access.py
```

Expected: `made …/target/release/bundle/access/<name> Access.app, signed with Apple Development;
its profile (…) lasts until <date>`.

## 3. Install it and start it from there

```bash
APP="$HOME/Applications/$(python3 -c 'import json;print(json.load(open("brand/brand.json"))["name"])') Access.app"
ditto "target/release/bundle/access/$(basename "$APP")" "$APP"
"$APP/Contents/MacOS/sy-access" autostart on
"$APP/Contents/MacOS/sy-access" register admin "$APP/Contents/MacOS/sy-access"
sleep 5   # the first start of a newly signed program takes a moment
"$APP/Contents/MacOS/sy-access" status
```

Expected in `status`: `"storage": "the data protection keychain, with class keys wrapped by a
Secure Enclave key"`.

## 4. Check it

1. **Keep a stand-in token** for a personal identity your policy names (this example uses
   `linear-personal`; any personal one works):
   ```bash
   printf 'not-a-secret-canary' | "$APP/Contents/MacOS/sy-access" token set linear-personal
   ```
   Expected: `linear-personal: token kept by the access process until you clear it`.
2. **No plain copy anywhere:**
   ```bash
   grep -rl not-a-secret-canary "$HOME/Library/Application Support/design.snds.sy" ; echo "found: $?"
   security find-generic-password -s design.snds.sy.access.vault ; echo "exit: $?"
   ```
   Expected: `found: 1` (nothing found), and `security` says the item "could not be found".
3. **It survives a restart:** `"$APP/Contents/MacOS/sy-access" autostart off`, then `… autostart on`.
   Then use that identity through the gateway, or run `sy-access status` and check that
   `kept_classes` lists `personal`.
4. **Clear it:** `"$APP/Contents/MacOS/sy-access" token clear linear-personal`. Expected:
   `kept_classes` is empty again.
5. **Paste** the outputs of steps 2–4, and anything unexpected, into the PR or the baton.

**Not tried yet:** the employer class. It opens with your session like the personal one (D288). D110 refuses employer identities before any token is
read, so this path waits for the signature check (SP2) and your word.

## What keeps a sign-in, and what loses it

_Checked 2026-12-21 against the code and on the personal MacBook Pro._

A Linear (or any MCP) sign-in goes to the running access process with `token.set`. Then the process
keeps it in the vault for that identity's class. When the token is renewed, the new one replaces it
in the vault.

| Event | Sign-in kept? | Why |
|---|---|---|
| The access process restarts | Yes | On the first use after the restart, the token is read back from `vault/<class>.sealed`. |
| A Synapse update | Yes | The access process is its own bundle (`<name> Access.app`). An app update doesn't touch it. When the recipe re-bundles it, it signs with the same identifier and team, so it finds the same keychain group. |
| A Mac reboot | Yes | The keys are `WhenUnlockedThisDeviceOnly`, and the process starts at login, after the Mac is unlocked. |
| The access process runs as a bare program (for example `target/release/sy-access serve`) | No | The keychain refuses it (`-34018`). Using an identity then fails with "kept token can't be opened". A new sign-in only lasts in memory. Run it from the bundle instead. |
| The bundle's profile runs out (free team: about a week) | Kept, but maybe unusable | The vault isn't touched. If macOS won't start the bundle, the process isn't running at all until the bundle is made again (step 1, then 2 and 3). On 2026-12-21 the installed bundle's profile had run out on 2026-11-24, yet its program still started for `status`. Whether a fresh `serve` still opens the keychain hasn't been tested. |
| The service revokes the refresh token, or it runs out | No | This is the one real reason to sign in again: `sy-access signin <identity> --mcp`. |

**From before D288:** a class other than the personal one (`app`, for the Linear app sign-in) had its
key behind Touch ID. Sign in to it once more and confirm the prompt; the key then moves to the new
way and nothing asks again. Until you do, that sign-in reads as not connected.

## The lock (D289)

Access locks when the Mac sleeps, by default; Settings, Device and security changes it. Each request
looks at the screen's lock itself. To see it work, choose "When the screen locks", then run this and
lock the screen before the 20 seconds are up. The second answer should be a refusal that says access
is locked:

```bash
sy=~/"Applications/Synapse.app/Contents/Library/LoginItems/Synapse Service.app/Contents/MacOS/sy"
"$sy" linear-mirror status </dev/null; sleep 20; "$sy" linear-mirror status </dev/null
```

It rests on `CGSSessionScreenIsLocked`, which Apple doesn't document, so check it on each new macOS.
It is as strong as the Mac's own lock: a Mac that asks for nothing on waking never locks access.

## Renewing by itself

`scripts/renew-access.py` does step 1.5 and steps 2–3 for you when the installed profile has 3 days
or less left. It builds the Xcode project with `xcodebuild -allowProvisioningUpdates` (no prompt
while Xcode is signed in to your Apple account), then signs the **installed** `sy-access` again with
the new profile. It never builds from the repo: it checks that the new program, signature removed,
is byte for byte the installed one. Then it carries the admin entry forward
(`register admin <installed> --next <new>`, [D202](../plan/decisions.md#d202)), swaps the bundle in,
restarts the access process, and checks `status`. If the new bundle won't start, the old one goes
back. A failure posts a macOS notification.

```bash
python3 scripts/renew-access.py --xcode-project "$HOME/Desktop/access/access.xcodeproj" --dry-run
python3 scripts/renew-access.py timer on --xcode-project "$HOME/Desktop/access/access.xcodeproj"
```

`--dry-run` does everything up to the carry-forward and changes nothing installed. `timer on` checks
every hour and at login. Xcode may keep a profile until it has run out; then the access process
already running keeps working, and the next check (or the one at login, after a restart) renews it.
The log is `~/Library/Logs/design.snds.sy.access-renew.log`; `timer off` removes it. The carry-forward edits `helpers.json` without you, so turning the timer on is your
call. It has D202's residual: whoever can edit this script can change what it carries forward.

## Undo

`"$APP/Contents/MacOS/sy-access" autostart off`. Then turn it back on from the old program, and
delete the bundle. The keychain items go with `token clear` for each identity. They are tied to the
bundle's identifier and to this Mac.
