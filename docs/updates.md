# Updates and releases

How the app updates itself, and what CI proves about the release path. The rules are shared by every snds app: the kit is [snds/app-updates](https://github.com/snds/app-updates), and the feed is the public repo [snds/releases](https://github.com/snds/releases). The decision is [D198](plan/decisions.md#d198).

## Today: the Mac's own rebuild

- After a merge, the Mac rebuilds the app, signs it, and stages a copy (`09-tools/review-refresh.py` in the workspace).
- The running app looks every five minutes. It offers **Restart to update**. An update not taken installs on quit.
- Only a build signed by the same Apple team is installed.
- The staged build's version reads `<x.y.z>-main.<commit time, UTC>`, the form every app shows. The app decides "newer" by commit and commit time.
- CI publishes nothing. The feed `sy-main` on snds/releases is empty. CI can't build the Mac bundle on the free Apple team.

## The page

The page ships inside the app. There is no server that could hold a newer page, so the page has no update path of its own: a new page arrives with a new build. The row in Settings → About is Unicron's `UpdateStatusRow`, fed the kit's status as it is (`app/src/lib/updates.ts`).

## What is ready for the web feed

| Part | Where | State |
|---|---|---|
| The feed address | `app/src-tauri/src/lib.rs` | `sy-main` on snds/releases, GitHub's hosts only |
| The updater's rules | `app/src-tauri/tauri.conf.json`, `plugins.updater` | Signed versions only; the passive Windows installer. The window has no updater permission |
| The app's key | `app/src-tauri/updater.pub`, built in by `build.rs` | **Not made yet.** With no file, the web feed is off |
| The key's ID | `RELEASE_KEY_ID` in `app/src-tauri/src/lib.rs` | Set it in the commit that adds `updater.pub`; a test fails otherwise |
| The publish job | `.github/workflows/ci.yml`, job `release-dry-run` | A dry run, by hand only |

A build follows the web feed only when all three hold: it has the key, its version is a stamped `-main.` one, and it has no local channel (so never the Mac's rebuild).

## What CI proves

- **Every push and pull request** (Linux, a few seconds): `scripts/release-dry-run.py`. It runs the kit's script tests, works out the version a push would get, stamps a copy of the repo and checks the lock still agrees, then signs a stand-in installer with a throwaway key, checks the signature, and writes the `latest.json` a publish would upload. It refuses a kit commit other than the one `app/src-tauri/Cargo.toml` pins.
- **By hand** ("Run workflow", tick "Release dry run"): the kit's real release workflow with `publish: false`. It builds and signs with a throwaway key and keeps the would-be `latest.json` as an artifact. Windows by default. These are paid minutes.

Run the quick one yourself:

```bash
git clone https://github.com/snds/app-updates /tmp/app-updates && git -C /tmp/app-updates checkout <the pinned commit>
python3 scripts/release-dry-run.py /tmp/app-updates --tauri node_modules/.bin/tauri
```

## Turning the web feed on

This waits for Sean (D198: the paid Apple membership for the Mac; a separate choice for Windows).

1. Make the key: `npm run tauri signer generate -- -w ~/.tauri/sy-updater.key`, from `app/`. Keep the private half in the password manager. Never commit it.
2. Commit the public half as `app/src-tauri/updater.pub`, and set `RELEASE_KEY_ID` to the key's ID. The command doesn't print the ID. Read it from the file's first line: `base64 -d app/src-tauri/updater.pub | head -1` shows `untrusted comment: minisign public key: <ID>` (sixteen hex digits).
3. Add the repo secrets `TAURI_SIGNING_PRIVATE_KEY` (and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` only if the key has a password) and `RELEASES_TOKEN` (a fine-grained token: snds/releases only, Contents read and write).
4. In `ci.yml`, make `release-dry-run` the publish job: run it on a push to `main`, make it need `checks`, pass the three secrets, and remove `publish: false`. The workflow's `concurrency` cancels a running run when a new push lands. The kit's publish job has its own group that doesn't cancel, but that group can't stop the whole run from being cancelled. So give pushes to `main` a group that doesn't cancel (`cancel-in-progress: false` for `push` on `main`), as the contract asks.

Known gaps before step 4 works:

- **The kit's workflow may not find the lock file.** It turns on npm caching without saying where `package-lock.json` is, and here it is in `app/`, not at the root. The by-hand dry run shows whether this stops the run. If it does, the fix is in the kit.
- **The Windows installer has no service in it.** Today CI builds the app and the service as two programs, with no installer. An installer must carry `sy-service.exe` beside the app.
- **The Mac's helper app is built for one chip.** `app/scripts/tauri.mjs` builds the service for the machine's own chip; the kit builds a universal bundle.
- **The Mac needs a Developer ID and a provisioning profile.** The kit's workflow signs ad hoc and has no step for either.
