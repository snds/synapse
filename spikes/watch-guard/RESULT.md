# Spike: file watcher vs Obsidian Linter

**Question:** Do Synapse's file watcher and Obsidian Linter fight over the same file?

**Answer: not with your current settings, and six rules keep it that way.**

- **The Linter only runs when you save a file by hand in Obsidian.** It never reacts to a file another program changed.
- **Synapse never writes a file back because it changed.** It re-indexes.

So there's no loop to start. The two real risks are smaller:

- **A generated view the Linter would reformat.** Synapse's output must already be Linter-clean.
- **Synapse writing a file while Obsidian holds unsaved typing in it.**

The watcher test passed **9 of 9** checks, in **6 of 6** runs.

**Run:** 2026-10-15, `notify` 8.2 with `notify-debouncer-full` 0.7 (FSEvents on macOS 27), on the Work MBP. Code: [`src/main.rs`](src/main.rs).

```bash
cd /Users/sean.sands/Projects/synapse/spikes && cargo run --release -p watch-guard
```

## Your settings (read, not changed)

**Obsidian Linter 1.31.2:**

- **Lint on save:** on. It lints the current file when you save it with the save command.
- **Lint on file change:** off. It never lints a file because something outside Obsidian changed it.
- **Folders ignored:** `.obsidian`, `00-bootstrap/templates`, `05-artifacts/archive`.
- **Rules on: 3 of 65.**
  - remove trailing spaces (no two-space line breaks)
  - collapse repeated blank lines
  - one space after list markers

**obsidian-git 2.38.5:** every automatic timer is off (commit, push, pull, pull on start, backup after change). Nothing changes files on its own.

## Checks

| # | Check | Result |
|---|---|---|
| 1 | An editor-style save (write in place) is seen as an external change | ok |
| 2 | Five autosaves 100 ms apart are reported as one changed file | ok |
| 3 | Synapse's own write (temp file + rename) is recognized by its hash and ignored | ok |
| 4 | No temp file is left behind | ok |
| 5 | An edit landing between Synapse's read and write makes Synapse back off | ok |
| 6 | A file changed a moment ago isn't written (quiet period) | ok |
| 7 | Synapse's view output is unchanged by your three Linter rules | ok |
| 8 | A sloppy template would be changed by them, so the check has teeth | ok |
| 9 | The rules leave a fenced block alone, such as a sealed note's `age` block | ok |

**Raw event counts vary from run to run.** One save gave 1 event. Five autosaves gave 2 to 6. Synapse's own write gave 2 to 6. macOS merges file events unpredictably, so **Synapse must never count events.** It reads the file, compares its hash, and decides from that, which is why every run classified correctly.

## Rules for the build

1. **Write atomically.** Write a dot-prefixed temp file in the same folder, then rename it, so editors ignore the temp file. Record the hash of what was written, and treat the matching event as Synapse's own echo.
2. **Compare and swap.** Just before writing, re-read the file. If its hash changed since Synapse read it, abort and re-plan. Never overwrite.
3. **Wait out a quiet period after outside changes:** 3 seconds after the last external change before writing that file. Obsidian autosaves about 2 seconds after typing stops, so unsaved typing has landed by then. A stricter option: skip files open in Obsidian's tabs, which `.obsidian/workspace.json` lists.
4. **Generated text must already be Linter-clean.** At import, Synapse reads the Linter's enabled rules. Every view template and writer is tested as a fixed point: running the rules over its output changes nothing.
5. **Skip unchanged writes,** as in the editor spike.
6. **Watch the settings themselves.** If Linter's "lint on file change" or an obsidian-git timer is turned on later, Synapse notices and says what it means for its writes.

## Not covered here

- **A live session with Obsidian open on the real vault.** Your settings mean the Linter can't react to Synapse's writes, so the remaining question is how Obsidian reloads a file Synapse changed while it's open. That gets checked in the first app build, on a test vault, never on yours.
- **Windows (`ReadDirectoryChangesW`) and Linux (`inotify`)** report events differently. The same hash-based rules apply. The Windows PC spike runs this test there.
