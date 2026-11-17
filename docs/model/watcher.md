# The watcher

The tray service keeps the index current as files change.
It re-reads only the files that changed, and it says what changed, file by file.
This is Stage L item L3.1 ([plan 18 §5.1](../plan/18-workspace-layers.md#51-the-live-parser)).

There is one watcher. It is the Stage 2 watcher (`sy_service::watch`), extended.
The live parser (`sy_service::parser`) applies its batches to the index.

## What one change costs

| What happened | What the index does |
|---|---|
| A file was saved | Reads that one file. |
| An editor saved through a temporary file | Reads the saved file. The temporary file costs nothing. |
| A folder moved or was deleted | Walks just that folder, or removes what it held. |
| An ignored file changed (a build folder, say) | Nothing. Each folder on the way is listed once per batch. |
| Something changed inside a nested repository | Nothing. It is a separate project. |
| `.gitignore` or `.ignore` changed | Walks everything, since the rules decide what is read. |
| A nested repository appeared or went | Walks everything, since its boundary decides what is read. |
| The system dropped events | Walks everything. |
| Nothing | Nothing. The watcher waits on the system's events and does no work in between. |

A walk of everything still reads only files whose size or modified time changed.

## Bursts

Events gather into a batch.
A batch closes after 100 ms of quiet, or 1 s after its first event.

While git holds its index lock (during a checkout, merge or rebase), the batch stays open until git is done, up to 30 s.
So one checkout is one batch.
The watcher finds the lock for a plain repository, a worktree or a submodule.

## Moves are seen as moves

A file that goes from one path and appears at another is reported as a move, not a delete and an add.
Exit test X8 depends on this: after a file moves, every direction naming the old path fails its check within one parse.

A move is recognised in this order:

1. **The permanent ID** in the frontmatter. This holds even if the file was edited too.
2. **The same bytes,** when only one removed file and one new file share them. When several do, files with the same name pair up.
3. **A folder that moved.** If `a/one.md` became `b/one.md`, then `a/` became `b/`. Every other file under `a/` pairs with the same path under `b/`. This catches look-alike files such as `.gitkeep`, and files edited during the move.

A move can be split across batches (a slow sync, say).
So a removed file waits 5 s for its new path to show up in a later batch.
A file that goes and comes back at the same path is a change, not a move.

Anything left over is a plain add or remove.

## What a batch reports

`Service::start_parser` hears an `Update` for each batch:

- `change`: what the app's `change` event carries. Its report's `moved` list now includes every kind of move, not only moves by ID.
- `delta`: the files added, changed, removed and moved. Each added or removed file carries its path, content hash, permanent ID and size. Each move says how it was recognised, and whether the bytes changed too.
- `dialect`: set when the workspace now fits a different dialect.
- `items`: the workspace's items the batch added, removed or changed in the one index (L3.2).

`Service::start` still hears only `change`, as before.

Later items read the delta to update only what a change touched:

- **Directions (L3.4)** look for steps whose path was removed or moved, and fail their check.
- **Summaries (L3.3)** regenerate the summaries of the folders a change touched.
- **Checks** already re-run on the changed paths.

## The dialect

Every file is classified through the index's dialect, as in a full walk.

When files appear or go, the parser checks the workspace's fit against the built-in dialects.
If it now fits another one (a PARA folder set arrives, say), the update says so, with the evidence.
Switching means rebuilding the index's cache.
Since L3.2 the parser switches by itself, at most once every 10 minutes ([one-index.md](one-index.md#when-the-dialect-changes)).

An index opened with a plain layout map has chosen its shape, so it is never re-checked.
Today the tray service opens its index that way, from its settings.

## What it doesn't do yet

- A change to `.git/info/exclude` isn't seen until the next full walk.
- Only the workspace's own folder is watched here. Sources read in place have their own watchers, and every source's items are in one index (L3.2, [one-index.md](one-index.md)).

## Where the code lives

- `sy-service`: `watch.rs` (batches, git's lock, nested `.git` folders) and `parser.rs` (the live parser).
- `sy-index`: `delta.rs` (the delta and move pairing) and `Index::update_delta`, `Index::refresh_delta` in `index.rs`.
- Tests: `crates/sy-index/tests/delta.rs`, and `crates/sy-service/tests/watcher.rs` on real file events.
  The real-event tests fail inside a sandbox that blocks file events; run them outside it.
