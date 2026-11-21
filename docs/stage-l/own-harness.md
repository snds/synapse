# Synapse's own harness

Stage L item L1.4, [plan 18 §3.2](../plan/18-workspace-layers.md#32-synapses-own-harness), threat T2, D236.

**In short:** every change Synapse's agent proposes passes one harness before a person sees it.
The harness is `workspace.correction`, in `harnesses/` with the other library harnesses.
It refuses a change that names no workspace rule, or that touches a project's files.
It also runs six gates.
A refused change never reaches the proposal list, and the agent is told why.

## What the agent reads first

The `rules` tool returns this list, in order, after the contract and the notices:

1. The workspace contract (`AGENTS.md`, or the file the layout calls the contract).
2. The organising rules: the dialect's layout (where each kind of file belongs), and the routing-map references the harness finds.
3. The item's directions, from the `directions` tool.
4. The policy chain: its layers and the limits in force.

Then it lists the harness's criteria, so the agent knows what it will be held to.

## What every proposal must say

`propose_change` and `propose_retire` take two more arguments.

- **`rule`:** the workspace rule the change serves. One of:
  - a path, with an optional `#section`: the contract, the routing map, a framework or a reference;
  - a session rule's id (or `session-rule:<id>`);
  - `layout:<pattern>`: a rule of the workspace's layout.
- **`effect`:** the change's guess, test and window, as the change ledger takes them (plan 16): `guess`, `test`, `window_days`, and optionally `class`, `fires`, `window_sessions`, `baseline`, `note`.

## The criteria

| | Gate | Refuses |
|---|---|---|
| c1 | The rule | No rule named, or one that isn't real: an order planted in an item, a section that isn't there, a file that isn't an organising rule, or a project's own file (LS1, T2) |
| c2 | Own folders only | Any project file: a project's folder, the layout's project and code rules, or what the policy chain protects (LS7) |
| c3 | 1. Routed | A file the layout has no place for, a file whose `type` disagrees with its place, or a retirement that doesn't land in the archive |
| c4 | 2. Not generated | A file a generator writes, a file that says it is generated, or an edit inside a section only the engine writes (`sy:begin`…`sy:end`, `sy:view`) |
| c5 | 3. Links and registry | A new link that doesn't resolve, a link left pointing at a removed file, a data file that no longer reads, or a skill without the frontmatter the registry needs |
| c6 | 4. Token budget | Growing the files every session loads past their budget |
| c7 | 5. Session rules | A session rule without a budget, a scope or an end date, or over the policy's limits |
| c8 | 6. Guess, test, window | No effect, a test of `none`, a window outside the policy's, or a row the change ledger's schema refuses |

Each criterion is a measured check with planted defects (`sy harness checks`).
The checks read one piece of evidence, `correction`, which the engine measures from the proposal and the workspace.
Each run is recorded like any harness run.

## Project files

Synapse reads project context to direct agents. It never writes it.

- A **project folder** is any folder that holds a file the layout types as a project (its README, its baton, or wsx's `PROJECT.md`).
- The layout's rules for project work count too: `project`, `code`, and any `project-…` subtype.
- The fence travels with the saved proposal. The writer refuses to apply a change to a fenced path, even if the saved file is edited later (`sy_write::store::Fence`).
- **One narrow exception: the baton fix ([D276](../plan/decisions.md#d276)).** The clean-up scan's baton fix (`cleanup.baton`, which is the `batons.size` fix) carries a baton fence (`Steward::baton_fence`, `Fence::batons`). That fence lets through a change to a project's `SESSION-STATE.md`, its `history/YYYY-MM.md` month files and its `history/README.md` index, and nothing else in the project. It lets it through only when the change moves text word for word (`sy_write::baton_fix::moves_only`). That means no word is lost, the baton's standing fields read the same, nothing is removed, and no word is written that wasn't there before or isn't one of the fix's own fixed lines. This is D100's no-loss guard, plus a check that nothing new is added. The writer runs it at save and again when the saved proposal is read back to be applied.
- A **handoff** writes the baton's Live handoff fields, but it isn't the app's own write. It is a person's click in Coordination, made with `sy_write::baton::set_fields` (only the named fields, plain one-line text). It is saved for that person to review, so it carries no fence.
- A Health issue whose file is project work is refused the same way.

What a project's owner must decide goes to that project's asks instead.

## The policy chain

The chain is read in order. Each layer is optional.

1. **Synapse's floor**, built in: 12,000 tokens for the auto-loaded files, 300 tokens and 365 days for a session rule, a 90-day window, and the files it never writes.
2. **The workspace:** `.sy/harness-policy.json`. It sets the floor for its own workspace, up to hard ceilings.
3. **Sources** (passed in by L2), then **the project**: `<project folder>/.sy/harness-policy.json`. These can only tighten.

```json
{
  "auto_load_budget_tokens": 8000,
  "session_rule_budget_tokens": 120,
  "session_rule_max_days": 90,
  "window_max_days": 60,
  "protect": ["notes/private/**"],
  "generated": ["docs/api/**"],
  "auto_load": [".cursor/rules/*.mdc"]
}
```

- A lower number replaces a higher one. A higher one is refused, and the chain says so.
- Lists only grow. A layer can't name a removal; an unknown field makes the layer unreadable.
- An unreadable layer breaks the chain. Then Synapse proposes nothing until a person fixes the file.

## Two settled points from L1.1

- **Where retired items go:** the layout's own archive. Sean's workspace uses `_archive`. A PARA workspace uses its archive folder, such as `4 Archive`. A layout with no archive rule uses `_archive`.
- **Agent configs:** Synapse never proposes changes to files that grant tools, hooks or permissions: `.mcp.json`, `.claude/settings.json` and `settings.local.json`, `.cursor/mcp.json`, `.vscode/mcp.json`, `.codex/config.toml` and `.gemini/settings.json`. Those change through the adopt gate's consent (L2.4) or `sy setup` (L5.2). It also never changes its own policy files or its own harness.

## A workspace's own copy

A workspace may keep `harnesses/workspace.correction.json`.
It is used only if a review approved it and it tightens the library's: every library check kept, no `must` made a `should`, no higher retry cap.
Otherwise the library's harness runs, and `rules` says why.

## Where the code lives

- `crates/sy-harness/src/steward.rs`: the reading list, the fence, the evidence and the gate.
- `crates/sy-harness/src/steward/policy.rs`: the policy chain.
- `crates/sy-harness/src/checks/steward.rs`: the eight checks and their planted defects.
- `crates/sy-service/src/mcp/`: the wiring in `propose_change`, `propose_retire` and `rules`.
- Tests: `crates/sy-harness/tests/steward.rs` and the `ls1_`/`ls7_` tests in `crates/sy-service/src/mcp/tests.rs`. For the baton exception: `sy-write` `store::tests::ls7_d276_*` and `baton_fix::tests`, and `sy-service` `cleanup::tests::ls7_d276_*`.

## What later items build on

- **L1.3** can pass the project Synapse works on, so its layer joins the chain.
- **L1.5** (built) adds the change-evaluator record to each proposal from the `effect` this harness already checks, with its `origin`; issue fixes and harness proposals now pass the gate too ([proposals.md](proposals.md)).
- **L2** passes each enabled source's policy layer.
- **L3.7** (built) writes a notice for every correction that passes, when it is applied, and proposes its directions again ([corrections.md](corrections.md)).
