# Stage 2 security review (stage start)

**Date:** 2026-10-16. **Scope:** what Stage 2 adds: a resident app that starts at login, the file watcher, the scheduler, notifications, the editor, the app lock, and signed updates. **Plan:** [06-security.md](../plan/06-security.md), risks W2, W5, W8, W12 and scenarios X2 and X8. **Item:** 1 in [STAGE-2.md](STAGE-2.md).

**TL;DR:** Nine threats, each with the answer Stage 2 builds and the test that shows it. Three are closed already: the Stage 1 carry-overs, and two gaps found while building the watcher (ignore rules and symlinks in targeted updates). The rest land with their items and are checked again before the release.

| # | Threat | Answer | Item | Test | State |
|---|---|---|---|---|---|
| T1 | **A resident program that starts at login** runs with more rights than it needs | It runs as you, never as an administrator. Autostart is a launch agent on the Mac and a logon task on Windows, on by default and off in Settings. Uninstalling removes it. | 3 | S12, and the autostart entry inspected | Planned |
| T2 | **The web view** loads remote content, or calls engine commands it shouldn't | No remote content. A content security policy limits scripts and connections to the app itself. The Tauri capability file lists each command the interface may call, and nothing else. | 3 | A test that a command outside the list is refused; the policy checked in the built app | Planned |
| T3 | **Notifications** show workspace text on a locked screen | Notification details are hidden on a locked screen by default. A notification names the kind of event, such as "A skill needs a fix." The text appears only in the app. | 4 | The default checked, with the screen locked | Planned |
| T4 | **The app's own writes** corrupt a file, or fight another writer | The editor and every fix go through the writer: compare and swap, atomic writes, the quiet period and undo. When the app and a plugin keep changing the same file back and forth, it stops and asks. | 4, 8 | S2 and S3 | Planned |
| T5 | **The watcher** is flooded, follows a symlink, or indexes what it shouldn't | Bursts become one walk. A file named by the watcher is read only if a full walk would read it (ignore files, `.git`, nested repositories, plain paths only). Neither follows symlinks. **Found and fixed here:** the targeted update followed a symlink to a file outside the workspace; it now checks the link itself, as the walk does. The 16 MB read limit applies. | 2 | `a_targeted_update_follows_the_walk_rules`, `a_symlink_is_never_read_as_a_file`; the 600-file burst test | **Done** |
| T6 | **Scheduled tools** run code that changed, keep running after a timeout, or read tokens from the environment | A schedule pauses when its tool's manifest or script changes, until it's approved again (X2). A timeout stops the tool's whole process tree. Scheduled runs get a minimal environment. | 1, 2 | `a_schedule_pauses_when_its_tool_changes`; the process-tree and environment checks in `tools_run_with_their_manifests` | **Done** (`f9ce9bf`, `7f63dfd`) |
| T7 | **The index leaks** through backups or other users | The index and its folder are readable by you only (Stage 1). The folder is excluded from Time Machine. | 1 | `tmutil isexcluded` on this Mac | **Done** (`f9ce9bf`) |
| T8 | **Someone at an unlocked computer** opens the app | The app lock: Touch ID or the password, Windows Hello or the PIN, after an idle timeout, and when the screen locks or the computer sleeps (D93). | 13 | X8 | Planned, waits on D92 and D93 |
| T9 | **A tampered update** | The Tauri updater accepts only builds signed with the app's update key. That key lives outside the repo, and releases are signed for each system (D94). | 15 | A build with the wrong signature is refused | Planned, waits on D94 |

## Two running copies

A second launch brings the first copy forward, so two services never refresh the same index at once. SQLite's locking would keep the index whole either way, but two watchers would double every update. Item 3 builds it.

## What `sy-os` changes (D92, proposed)

If D92 is approved, one crate may use `unsafe` to call the operating system. The review then also covers:

- **Each `unsafe` block** is small and says why it's sound. Every block is read again before the release.
- **No other crate** may use `unsafe`. The workspace's `unsafe_code = "forbid"` stays, with one exception for `sy-os`.
- **Bindings** come from maintained crates (`objc2` and Microsoft's `windows`), never hand-written declarations.
