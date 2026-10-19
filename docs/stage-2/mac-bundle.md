# The Mac app bundle, unsigned (Stage 2 item 16, rehearsal)

**TL;DR:** `npm run tauri build -- --debug --bundles app` now makes the whole Mac app: the app, and inside it the service as a helper app with its own bundle ID and no Dock icon (D91). It runs unsigned on this Mac, so packaging, autostart from the bundle and the uninstall can be rehearsed before signing. `sy-service --uninstall` removes what the app leaves outside its data folder, and `scripts/leftovers.py` is S12's check from outside. The check found two folders the web view leaves there, which the uninstaller now removes.

## What the build makes

```text
<Name>.app/Contents/
  MacOS/sy-app                                   the app (Tauri)
  Library/LoginItems/<Name> Service.app/         the service, as a helper app
    Contents/Info.plist                          design.snds.sy.service, LSUIElement (no Dock icon)
    Contents/MacOS/sy-service
```

- **The name comes from the brand file** (D37). `scripts/tauri.mjs` writes it into the build's config overlay and the helper's `Info.plist`; neither file in the repo spells it.
- **The app starts the helper's service** when none is running. It finds the first helper in `Contents/Library/LoginItems` that holds `sy-service`; in development the service sits beside the app instead.
- **Autostart points into the bundle.** The service writes its launch agent with its own path, which is now the helper's.

Checked on the Work MBP, 2026-10-18: the bundle has the shape above, `plutil -lint` passes the helper's `Info.plist`, and the bundled service runs (`--once`).

## Rehearsing it

1. Build: `cd app && npm run tauri build -- --debug --bundles app`. The bundle is in `target/debug/bundle/macos/`.
2. Install: copy it to `~/Applications`. Unsigned, it opens from Finder with Control-click → Open the first time.
3. Autostart: Settings → Start at login, then `cat ~/Library/LaunchAgents/design.snds.sy.service.plist`. Its program is the helper inside the installed app.
4. Uninstall: quit the service from its menu, then run the helper's `sy-service --uninstall` (inside the app: `Contents/Library/LoginItems/<Name> Service.app/Contents/MacOS/`), and delete the app. `--uninstall --purge` removes the data folder too.
5. Check: `python3 scripts/leftovers.py`. It passes when nothing is left outside the data folder.

## What the check found already

While the app is in use, its web view keeps two folders outside the data folder:

- `~/Library/Caches/design.snds.sy`
- `~/Library/WebKit/design.snds.sy`

Deleting the app alone leaves both, so S12 would fail. `sy-service --uninstall` removes them, with the launch agent and the rest of the list in `uninstall.rs`; the data folder stays unless `--purge`. It refuses while the service runs, since the service would write them again.

## Still to come with signing

- Developer ID signing and notarization (they need the paid membership, D94).
- Registering the helper with `SMAppService`, so macOS lists it under Login Items with the app's name. Unsigned, a launch agent written by the service does the same job.
- An uninstall entry the app offers itself (Settings, and the Windows installer's uninstall step), which runs `--uninstall`.
- The updater (the service updates with the app). It also waits on where updates are published: the repo is private, so its releases can't serve an updater.
