# The harness graph

The graph is a harness's diagram, design view, as data the app can draw straight away.
It is Stage L item L4.2 ([plan 18 §5.4](../plan/18-workspace-layers.md#54-harnesses-you-can-see-and-manage), D248), for screen SY-41.
The code is `sy_harness::graph::graph`; the service method is `harness_graph` (param `id`).
L4.3 draws it.

## What it is built from

- The harness file: its criteria, their checks and what each one reads.
- Its load chain in this workspace: the router's load set plus the area hub's chain, foundations first (the same `plan` the brief uses).
- The workspace's tools that implement a measured check.

Nothing is drawn by hand. The same harness and workspace always give the same graph, byte for byte.
A file the harness doesn't read changes nothing.

The service draws the copy the gate reads: the workspace's own `harnesses/<id>.json`, else the library's.

## Nodes

Node kinds match the Graph Node component (`Kind=Read|Step|Gate|Tool`).

| Kind | Id | One for each |
|---|---|---|
| `read` | `read:<path>` | file in the load set, in load order; then each file a criterion reads, in first-named order |
| `read` | `need:<words>` | reading the workspace can't supply (`supply: missing`), or that binds per task or per project |
| `step` | `step:work` | the work itself ("Make the component spec") |
| `step` | `step:self-check` | the check against every criterion before claiming done |
| `gate` | `gate:<criterion>` | `must` and `must not`, in the harness's order (a `should` is not a gate; the self-check lists it) |
| `tool` | `tool:<check>` or `tool:<manifest path>` | built-in check, or workspace tool, that decides a measured gate; a check nothing here decides is drawn with `supply: missing` |

Each node also carries `role` (a read's tier — foundation, hub, spoke — or file kind; a gate's class; a tool's origin), `from` (its source), `criteria` it serves, and a gate's `level` and `counts`.

## Edges and ports

Edge kinds match the Graph Edge component (`Kind=Context|Tool|Check`).

- **context:** a loaded read into the work; a read a criterion names into the self-check; the work into the self-check.
- **check:** the self-check into each gate.
- **tool:** a gate into each tool that decides it.

Ports are typed by edge kind. A node lists `inputs` and `outputs` (`in:context`, `out:check`, …), and every edge names the ports it joins.

## Layout

Every node has a `place`: its `column`, its `row` in that column, and a box in the design's pixels (208 × 62).

- Column 0: reads. Column 1: the work, then the self-check under it. Column 2: gates, then their tools under them.
- Each column is centred on the tallest. The graph's `width` and `height` are the canvas.
- Every edge runs right, or down within a column. No two nodes overlap.

L4.3 can draw these boxes as they are, or give `column` and `row` to ELK as a layered order.

## Groups

Reads are grouped by tier or kind, gates by class, and tools as one.
When there are more than eight reads, gates or tools, their groups with more than one member start `collapsed`.
The places are for the open layout; laying out collapsed groups is L4.3's.

## Exit test X11

`crates/sy-harness/tests/graph.rs` draws every library harness on all ten T2 workspaces, plus any `harnesses/*.json` they hold.
It checks every node is placed and apart, every edge joins real ports of its kind and runs right or down, and nothing floats free.
For Sean's workspace, run it with `SY_T1C_ROOT=<workspace> cargo test -p sy-harness --test graph -- --nocapture`.
