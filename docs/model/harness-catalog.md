# The harness catalog

The catalog lists every harness the app can see, one row each.
It is Stage L item L4.1 ([plan 18 §5.4](../plan/18-workspace-layers.md#54-harnesses-you-can-see-and-manage)), screen SY-40.
The code is `sy_harness::catalog`; the service method is `harness_catalog`.

## Where the rows come from

- **The library:** the app's built-in harnesses (`harnesses/` in this repo).
- **The workspace:** each `harnesses/<id>.json` at the workspace's root.
- **Every connected source:** each `harnesses/*.json` the source holds, at any depth.

The workspace's and the sources' harnesses come through the [one index](one-index.md), as items of kind `harness`.
A muted source's harnesses are listed with the state `muted`. They are never live and never block.

A source's harness is read where its last listing left it: a local folder in place, a git source from the cache's checkout (`sy_source::read_listed`).
Nothing is fetched and nothing is written.
If the file changed since the listing, or the source hasn't been listed yet, the row says so instead of showing old words.
A file that isn't a valid harness is listed too, with why.

## What one row says

| Field | Means |
|---|---|
| `group` | `output`, `domain`, `role` or `own` (see below) |
| `origin` | `library`, or the source id and its kind, and the file's path |
| `state`, `live` | The switch state from the index (`on`, `muted`, `off`); the library's are always on |
| `used` | The gate reads this copy for its id |
| `reviewed` | A review approved this copy's hash (the library's own, or an applied proposal's) |
| `controls` | What it loads, in order: its load set, then the files its criteria read |
| `gates` | Every `must` and `must not`, with what decides it and whether that counts today |
| `supports` | Each file it reads and each check behind a measured gate, with where it comes from |
| `gaps` | Readings this workspace doesn't supply |
| `last_run` | Its newest run in the run records |
| `surfaces` | For each agent app: can it block there |

The whole catalog also carries `sources` (how many sources hold the harnesses listed) and `week` (the last seven days' runs: passed, failed, blocked).

## Which copy the gate uses

The gate reads one copy per id: the workspace's own `harnesses/<id>.json`, else the library's.
That copy is `used`.
Any other copy of the same id is listed, but it can't block until it is the one the gate reads.
So a source's harness never blocks; adopting it into the workspace is what makes it count.

## Can it block

A harness can stop an agent in an app only when all of these are true:

- the app can block at all (today only Claude Code's stop hook);
- the gate reads this copy (`used`);
- a review approved it (`reviewed`);
- at least one of its gates counts.

## Groups

A harness says its group in `scope.kind`: `output` (the default), `domain` or `role`.
The field is optional in `harness.schema.json`, so existing harnesses keep their hash.

Synapse's own harness (`workspace.correction`, L1.4) is its own group (`own`, shown with the app's name).
Only the library's or the workspace's copy gets that group.
A source can't make its harness look like Synapse's own by giving it the same id.

## For later items

- **L4.2, graph derivation:** a row's `controls`, `gates` and `supports` are the nodes the diagram draws.
  It is built: see [harness-graph.md](harness-graph.md).
- **L4.6, create and edit:** built. "New harness" opens SY-44, and an open harness can be edited or retired: see [harness-authoring.md](../stage-l/harness-authoring.md).
