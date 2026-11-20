# The Mac app bundle, unsigned (Stage 2 item 16, rehearsal)

**TL;DR:** `npm run tauri build -- --debug --bundles app` now makes the whole Mac app: the app, and inside it the service as a helper app with its own bundle ID and no Dock icon (D91). It runs unsigned on this Mac, so packaging, autostart from the bundle and the uninstall can be rehearsed before signing. `sy-service --uninstall` removes what the app leaves outside its data folder, and `scripts/leftovers.py` is S12's check from outside. The check found two folders the web view leaves there, which the uninstaller now removes.

## What the build makes

```text
<Name>.app/Contents/
  MacOS/sy-app                                   the app (Tauri)
  Library/LoginItems/<Name> Service.app/         the service, as a helper app
    Contents/Info.plist                          design.snds.sy.service, LSUIElement (no Dock icon), NSLocalNetworkUsageDescription; the helper is signed as a bundle (ad hoc unless `APPLE_SIGNING_IDENTITY` is set), so macOS knows it as design.snds.sy.service and can ask for Local Network access
    Contents/MacOS/sy-service
    Contents/MacOS/sy                            the CLI, beside the service: what agent apps' entries run
```

- **The name comes from the brand file** (D37). `scripts/tauri.mjs` writes it into the build's config overlay and the helper's `Info.plist`; neither file in the repo spells it.
- **The app starts the helper's service** when none is running. It finds the first helper in `Contents/Library/LoginItems` that holds `sy-service`; in development the service sits beside the app instead.
- **Agent apps run the bundle's `sy`.** The service places each `*-sy` entry with the `sy` beside it, and the app's Agent apps view prints its command with that path. A `cargo build` no longer changes what the entries run; only installing a new build does. The access process knows that `sy` by path and SHA-256. You register it once, in your own terminal; `scripts/rebuild-mac.sh` prints the line when it isn't registered and never registers it itself. After that each rebuild keeps it accepted ([D272](../plan/decisions.md#d272)): once the new build is signed, it adds that build's hash to your entry with `sy-access register helper … --next …`, before the install swaps it in. `scripts/sign-mac.py` signs `sy` before the helper that holds it.
- **Autostart points into the bundle.** The service writes its launch agent with its own path, which is now the helper's.

Checked on the Work MBP, 2026-10-18: the bundle has the shape above, `plutil -lint` passes the helper's `Info.plist`, and the bundled service runs (`--once`).

## Rehearsing it

1. Build: `cd app && npm run tauri build -- --debug --bundles app`. The bundle is in `target/debug/bundle/macos/`.
2. Install: copy it to `~/Applications`. Unsigned, it opens from Finder with Control-click → Open the first time.
3. Autostart: Settings → Start at login, then `cat ~/Library/LaunchAgents/design.snds.sy.service.plist`. Its program is the helper inside the installed app.
4. Uninstall: run `sy uninstall --apply` first, which undoes what Synapse wrote outside its folders (git's helper, agent apps' MCP entries, the workspace's rules; [D208](../plan/decisions.md#d208)). `sy-service --uninstall` refuses until that's done. Then quit the service from its menu, and run the helper's `sy-service --uninstall` (inside the app: `Contents/Library/LoginItems/<Name> Service.app/Contents/MacOS/`), and delete the app. `--uninstall --purge` removes the data folder too.
5. Check: `python3 scripts/leftovers.py`. It passes when nothing is left outside the data folder.

## What the check found already

While the app is in use, its web view keeps two folders outside the data folder:

- `~/Library/Caches/design.snds.sy`
- `~/Library/WebKit/design.snds.sy`

Deleting the app alone leaves both, so S12 would fail. `sy-service --uninstall` removes them, with the launch agent and the rest of the list in `uninstall.rs`; the data folder stays unless `--purge`. It refuses while the service runs, since the service would write them again.

## Signing with an Apple Development identity (2026-10-19)

- **`python3 scripts/sign-mac.py`** after the build signs the helper, then the app, with hardened runtime, and checks the whole bundle verifies. It finds the one Apple Development or Developer ID Application identity in the keychain (or `SY_SIGN_IDENTITY`); nothing personal is kept in the repo. Run it outside the Bash sandbox, where the keychain's trust service can be reached. Tauri's own ad-hoc signature covers only the app binary and doesn't seal the bundle, so the script replaces it.
- **Signed with Sean's free personal team (2026-10-19):** the bundle verifies, the helper carries the team, and the signed service runs. It isn't notarized, so a downloaded copy would be refused; one built on the Mac opens.
- **The Touch ID key needs a provisioning profile.** A team-signed program asking for a data-protection keychain item bound to the current Touch ID set gets `-34018` ("A required entitlement is not present"): the item needs the app's identifier entitlement, which only comes with a profile. Free-account profiles mean registering the app's identifier and this Mac with the team, and they expire after a short time (7 days on iOS); a paid membership's last a year. Sean decides which (STAGE-2 item 14).

## Rebuilding from main (2026-10-28)

**`bash scripts/rebuild-mac.sh [--trust <tool>]`** quits the running app and service, pulls main here and in the workspace (in the workspace it rebases local commits with edits set aside, and builds anyway if that conflicts, since agent sessions commit there), builds the CLI and the bundle, signs it, opens it and waits until it runs. If a step fails it says which one and stops; if the app doesn't start it shows the bundle in Finder. `--trust vqa` then asks you to trust that workspace tool. Sean's one-line rebuild had chained these with `&&`, so a failing step skipped the `open` without saying why.

## Checking in WebKit (2026-10-20)

The Mac app draws its window with WebKit, while the app's other checks run in Chrome. **`scripts/webkit-shot.swift`** renders a page in WebKit off screen and saves a PNG (usage in its header). It found that no icon drew in WebKit: Unicron's `Icon` centred its SVG glyph with `text-anchor="middle"`, which WebKit measures before the font's ligature joins the letters. Fixed upstream in snds/unicron#49, released as `@unicron/ui` 0.13.1, which the app now uses. Off screen WebKit runs no CSS transitions, so the script switches them off; without that, anything with `transition-all` keeps its starting colour and looks broken when it isn't.

## Still to come with signing

- Developer ID signing and notarization (they need the paid membership, D94).
- ~~Registering the helper with `SMAppService`~~ Done 2026-10-19 (STAGE-2 item 14): from the signed bundle, starting at login registers the helper as a login item, listed with the app's name.
- An uninstall entry the app offers itself (Settings, and the Windows installer's uninstall step), which runs `--uninstall`.
- The updater (the service updates with the app). It also waits on where updates are published: the repo is private, so its releases can't serve an updater.
