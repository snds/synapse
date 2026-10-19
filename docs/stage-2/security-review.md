# Stage 2 security review (stage start)

**Date:** 2026-10-16. **Scope:** what Stage 2 adds: a service program that starts at login (D91), the local API between it and the app (D96), the file watcher, the scheduler, notifications, the editor, the key-guarding unlock (D93), and signed updates. **Plan:** [06-security.md](../plan/06-security.md), risks W2, W5, W8, W12 and scenarios X2 and X8. **Item:** 1 in [STAGE-2.md](STAGE-2.md).

**TL;DR:** Ten threats, each with the answer Stage 2 builds and the test that shows it. Three are closed already: the Stage 1 carry-overs, and two gaps found while building the watcher (ignore rules and symlinks in targeted updates). The rest land with their items and are checked again before the release.

| # | Threat | Answer | Item | Test | State |
|---|---|---|---|---|---|
| T1 | **A service that starts at login** runs with more rights than it needs | It runs as you, never as an administrator. Autostart is a launch agent on the Mac and a logon task on Windows, on by default and off in Settings. Uninstalling removes it. | 3 | S12, and the autostart entry inspected | Planned |
| T2 | **The web view** loads remote content, or calls engine commands it shouldn't | No remote content. A content security policy limits scripts and connections to the app itself. The Tauri capability file lists each command the interface may call, and nothing else. | 3 | A test that a command outside the list is refused; the policy checked in the built app | Planned |
| T3 | **Notifications** show workspace text on a locked screen | Notification details are hidden on a locked screen by default. A notification names the kind of event, such as "A skill needs a fix." The text appears only in the app. | 5 | The default checked, with the screen locked | Planned |
| T4 | **The app's own writes** corrupt a file, or fight another writer | The editor and every fix go through the writer: compare and swap, atomic writes, the quiet period and undo. When the app and a plugin keep changing the same file back and forth, it stops and asks. | 5, 9 | S2 and S3 | Planned |
| T5 | **The watcher** is flooded, follows a symlink, or indexes what it shouldn't | Bursts become one walk. A file named by the watcher is read only if a full walk would read it (ignore files, `.git`, nested repositories, plain paths only). Neither follows symlinks. **Found and fixed here:** the targeted update followed a symlink to a file outside the workspace; it now checks the link itself, as the walk does. The 16 MB read limit applies. | 2 | `a_targeted_update_follows_the_walk_rules`, `a_symlink_is_never_read_as_a_file`; the 600-file burst test | **Done** |
| T6 | **Scheduled tools** run code that changed, keep running after a timeout, or read tokens from the environment | A schedule pauses when its tool's manifest or script changes, until it's approved again (X2). A timeout stops the tool's whole process tree. Scheduled runs get a minimal environment. | 1, 2 | `a_schedule_pauses_when_its_tool_changes`; the process-tree and environment checks in `tools_run_with_their_manifests` | **Done** (`f9ce9bf`, `7f63dfd`) |
| T7 | **The index leaks** through backups or other users | The index and its folder are readable by you only (Stage 1). The folder is excluded from Time Machine. | 1 | `tmutil isexcluded` on this Mac | **Done** (`f9ce9bf`) |
| T8 | **Someone at an unlocked computer** opens the app, or reads what the service saved | The key-guarding unlock (D93): a device data key held by the keychain (current Touch ID set) or a Hello passkey with PRF. The service keeps it in memory only while unlocked. Saved proposals and undo records are encrypted to it (D97). It locks after the idle timeout, the screen lock or sleep. | 14 | S14 and X8; `locked_means_locked` | Built and tested with a test key: sealing, the lock, the API's refusals. The providers wait for signing |
| T9 | **A tampered update** | The Tauri updater accepts only builds signed with the app's update key. That key lives outside the repo, and releases are signed for each system (D94). | 16 | A build with the wrong signature is refused | Planned; Sean decides signing at item 16 |
| T10 | **Another user, process or computer** talks to the service | The local API (D96) is a Unix socket in a folder only you can open, with each connection's peer credentials checked, or a named pipe whose access list names only you, which refuses remote clients and checks each client process. A versioned `hello` comes first, and unknown methods are refused. | 4 | S13: a connection as another user, and one from another computer, refused | Planned |

## Two running copies

Only one service runs. Its socket or pipe doubles as the lock: a second copy finds the first one and exits, so two watchers never refresh the same index at once. SQLite's locking would keep the index whole either way, but every update would happen twice. Item 3 builds it.

## Reaching outside the app (UI review round 1, 2026-10-17)

Projects (F9) adds four service methods that act outside the workspace. Each runs only when you press its button, and each is on the window's allow-list (T2), now 37 methods with Health's tools.

- **`open_url`** opens an address in your default browser. Only `http` and `https`, with no spaces, quotes or control characters, and on Windows through the URL handler rather than `cmd /c start`, which would read `&` as a second command. A file or an app's own scheme can't be opened this way.
- **`project_tickets`** reads a GitHub repository's open issues and pull requests through your own `gh`, with prompts off and a 20-second deadline. The repository must be a plain `owner/repo` name. Nothing is written; the tickets only go into a resume prompt you read first.
- **`project_timeline` and `project_connections`** read a baton the index knows (no other path is accepted) and run `git log` and `git remote` read-only, with deadlines. The index lock is let go before git runs.
- **`resume_launch`** starts Claude Code in a terminal window, here or as a cloud session (`claude --cloud`). The prompt goes in a file and is read with `cat`, so no text in it reaches a shell as code; the folder is quoted. The prompt and the script are written to the data folder's `resume/` (0700, files 0600 and 0700). The folder must exist and be a full path. A cloud session sends the prompt to Anthropic's service, which is the point of the button; the dialog says so before Start.
- **`profile`** reads your name and the device's name from the system. It's open while locked, as a lock screen shows them; it holds no workspace content.

## The workspace's tools, from Health (item 7, 2026-10-18)

Health's Tools tab runs doctor, the harness and the nightly rebuild. Three window methods (`tools`, `tool_run`, `tool_jobs`) bring the allow-list to 37.

- **Through the tool runner, with its rules.** A run that writes is refused unless the call says `allow_write`, and the app sends that only after its dialog says what the run changes. Today's only writing run is the nightly rebuild, which writes generated files directly, not as a proposal; git keeps what it replaces.
- **Only your workspace's tools (D80).** The service runs tools only from the workspace you chose in Settings, never from an imported one, and only when the manifest names them; a script without a `tool.json` can't be started from the window.
- **A minimal environment.** Runs get only the variables a tool needs (`KEPT_ENV`), so a token in the service's environment never reaches a tool. Each run stops at its timeout, with its whole process tree.
- **One run per tool, in the background.** A second start while one runs returns the run already going. Output is kept capped (16 KB of each stream's end) and only in memory; it isn't written to disk.
- **While locked,** none of the three methods answers (the lock's usual rule).

Tested in `a_tool_runs_from_health_in_the_background` (service) and `tools.test.ts` (app).

## Uninstalling (S12, 2026-10-18)

`sy-service --uninstall` deletes files, so it's narrow: autostart off, then only the paths in `uninstall.rs` (named for the app's identifiers, in the system's per-user folders), and the data folder only with `--purge`. A link among them is removed itself, never followed. It refuses while the service runs. It's a command you run, not a window method. `scripts/leftovers.py` checks the same list from outside, read-only. Tested in `uninstall_removes_what_it_left_and_keeps_the_data_unless_purged`, against a temporary home folder.

## Batons that fix themselves (D100, 2026-10-18)

The service now writes one kind of fix without review: a baton's move to `history/` and its index links. It is the first write that doesn't wait for you, so it is fenced on every side.

- **Only batons and their history.** The loss guard refuses a fix that touches any file other than a baton, its month files and its index. Archived batons and worktree copies aren't batons to the checks.
- **Nothing lost.** Every word of the baton and its month files before is still there after, as many times, and the Live handoff's standing fields read the same. A fix that fails this waits for review.
- **Not while someone is writing.** The baton must have been still for two minutes; until then the writer refuses (busy) and the service looks again after the wait. Compare and swap refuses a file that changed since the check read it.
- **Undoable.** Each fix is kept as an applied proposal, sealed like any other (T8), so undo puts it back and removes the files it made. If the record can't be saved, the fix is put back at once.
- **Never a fight.** A baton changed back twice within a minute is set aside, as for any fix (T4).

Tested in `a_baton_fixes_itself_once_still_and_can_be_undone` (service) and `the_guard_passes_a_split_and_stops_any_loss` (engine).

## What `sy-os` changes (D92, approved)

One crate may use `unsafe` to call the operating system: Touch ID and Hello, the pipe's access list and client check, the title bar setting, and job objects. The review also covers:

- **Each `unsafe` block** is small and says why it's sound. Every block is read again before the release.
- **No other crate** may use `unsafe`. The workspace's `unsafe_code = "forbid"` stays, and `sy-os` is the one crate with its own lint table.
- **Bindings** come from maintained crates (`objc2` and Microsoft's `windows`), never hand-written declarations.

## Links to items (D107, 2026-10-19)

A link can now open the app at an item, from a chat, an email or a status page: `sy-app://health?issue=…`. Anything on the machine can send one, so links only show.

- **A link only navigates.** Each place has a list of the parameters it reads to show something (`app/src/lib/links.ts`); anything else is dropped. Projects' `resume`, which opens the Resume dialog, isn't on the list. No link applies, approves, runs or sends anything: those still take a click in the app. A link to a place the app doesn't have is refused with a message. Tested in `links.test.ts`.
- **Another app can register the same scheme.** Then a click might open that app instead. A link carries only where to go, never a secret or content (`sy://` stays the secret-reference scheme, D37), so all it leaks is which item you opened.
- **The app keeps one waiting link**, and only its own scheme's (`take_link`, tested). The single-instance plugin hands a second start's link to the running app, so Windows doesn't run two copies against the service.
- **`web_base`** runs `git remote get-url`, `git symbolic-ref` and `git rev-parse` read-only in the workspace, with deadlines, and returns only the GitHub address, branch and commit. The window's allow-list is now 54 methods.
- **A status page's address** comes from the project's own `roadmap.html` (`data-status-page`), only when it's `https://`, and opens through `open_url`.
- **Two new dependencies,** both from the Tauri project's own plugins repository and pinned to releases at least two weeks old: `tauri-plugin-deep-link` 2.6.1 and `tauri-plugin-single-instance` 2.5.2. On the Mac and Windows they add 3–4 crates; their Linux D-Bus stack builds only on Linux.

