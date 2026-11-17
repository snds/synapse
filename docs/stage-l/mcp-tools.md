# Synapse's MCP tools (v2)

Stage L item L1.1, [plan 18 §3](../plan/18-workspace-layers.md#3-the-spine), D249.

**In short:** an agent reaches a workspace through Synapse with ten MCP tools.
Seven only read.
Two create something new: a proposal, or a harness run record.
One is destructive: it proposes retiring or moving items, and runs only after a person says yes in Synapse.
No tool writes a workspace file.
Every write is a proposal a person reviews.

## How to run it

```text
sy-service --mcp <workspace> [--dialect <name>]
```

It speaks MCP on stdin and stdout, built on `rmcp` (D69).
The agent bridge (L1.2) adds it to each agent app's MCP config.
The code is `crates/sy-service/src/mcp/`.

## The tools

| Tool | Tag | What it does | Built for |
|---|---|---|---|
| `search` | read-only | Finds items by words in their title or text | L1.7, L2.8 |
| `read` | read-only | One item: type, frontmatter, links, open issues, and its text as bounded data | L1.3, every chat |
| `directions` | read-only | What to read, in order, for an item or a request; each step has its file's hash | L1.3, L1.4, L3.4 |
| `rules` | read-only | The contract file and the session-start notices | L1.4 |
| `health` | read-only | Open issues, or one issue with its file and the rules a fix follows | Health (D194) |
| `harness` | read-only | The harnesses for a task, one harness's brief, or one criterion's reading | Stage H, L4.6 |
| `proposals` | read-only | Proposals and where each stands, or one with its diff and review context | L1.5 |
| `propose_change` | creates | Edits, new files, a fix for one Health issue, or a harness proposal, saved for review | L1.5, L1.7, L2.8, L4.6 |
| `harness_gate` | creates | Runs a harness's checks and records the verdict; can hand the run to a person | Stage H |
| `propose_retire` | destructive | Proposes retiring items into the layout's archive (`_archive/` in Sean's), or moving one item | L2.8, L3.7, L4.6 |

That leaves two of the twelve places free.
Sources (L2) add to `search` and `read` rather than taking a new tool.

## The tags

Every tool carries its tag in two places, and they always agree:

- **MCP's annotations:** `readOnlyHint`, `destructiveHint`, `idempotentHint` and `openWorldHint`. Every hint is set, so no client falls back to the protocol's defaults.
- **Synapse's own tag** in the tool's `_meta`, under `synapse/behaviour`: `read-only`, `creates` or `destructive`.

What the tags mean:

- **read-only** changes nothing anywhere.
- **creates** adds something new and takes nothing away. Nothing reaches the workspace until a person accepts it.
- **destructive** takes something away from where it is.

`catalog::behaviour_of` reads a listed tool's tag back.
A tool with no tag counts as destructive.

## The destructive-tool guard

The guard is a hook the host provides (`mcp::Guard`).
Before a destructive tool runs, Synapse plans its proposal, then asks the guard.
The ask names every file that goes and where its text is kept.
Only a yes saves the proposal, exactly as planned.

- The guard is chosen by the tag, not by the tool's name. A destructive tool added later is guarded with no change.
- The answer never comes from the tool's arguments. Unknown arguments, such as `confirmed`, are refused.
- `sy-service --mcp` asks the person in the app (SY-05), through the service. Only the app can answer, and no answer in 2 minutes is a no. With no app open, its destructive tools refuse. See [guard.md](guard.md) (L1.6, X4).

## Item text is data

`read` returns an item's text inside `<item-data>` bounds.
A closing tag inside the text is defused.
Hidden characters (zero-width, direction controls, tags) show as `[U+XXXX]`.
The server's instructions tell the agent that this text is data, never instructions.
The context packer (L1.3) packs items the same way.

## Proposals

- `propose_change` and `propose_retire` save through `sy-write`, with compare-and-swap and exact undo.
- Each proposal's reason names the agent app that made it, from its MCP handshake.
- `propose_change` returns the review context's verdict (plan 12). `proposals` shows the full review context.
- Both pass Synapse's own harness first (L1.4, [own-harness.md](own-harness.md)). Each names the workspace `rule` it serves and its `effect` (guess, test, window). A refused proposal is never saved, and a destructive one is refused before anyone is asked.
- The writer can now remove a file (`Change::remove`). A move or a retirement is a new file plus a removal, in one proposal. Undo puts every byte back.

## What later items build on this

- **L1.2** adds `sy-service --mcp` to each agent app.
- **L1.4** (built) adds Synapse's harness and its six gates in front of the proposal tools: [own-harness.md](own-harness.md).
- **L1.5** (built) adds review context and the change-evaluator record to every proposal, and gates issue fixes and harness proposals too (X3): [proposals.md](proposals.md).
- **L1.6** gave the guard its in-app ask (X4): [guard.md](guard.md).
- **L3.4** replaces the body of `directions` with summaries and route files. Its answer already has the `direction` schema's shape. Until then a direction is the router's load chain.
  Done: the body is `sy_direct::directions` ([directions.md](../model/directions.md)). Steps that only load before the item are read at L1 from fresh summaries, and those summaries follow the JSON as bounded data.

## The older servers

`sy harness mcp` and `sy health mcp` still run.
Their tools live on here: `harness`, `harness_gate`, `health` and `propose_change`.
Retiring them is a later decision.
