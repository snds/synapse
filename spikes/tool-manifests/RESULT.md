# Spike: tool manifests

**Question:** Can `tool.json` (model v1 §11) describe five real workspace tools?

**Answer: yes, they all validate.** But writing them exposed four things the schema can't say, and the most important is safety. One tool is read-only by default, yet a single flag makes it write into the workspace. Today's schema forces one answer for the whole tool. The fix is small and additive: proposed as D78.

**Run:** 2026-10-15. Manifests: [`09-tools/`](09-tools/), laid out as they would sit beside each script in the workspace. Nothing was written to the workspace itself; that waits for a fix-back approval.

## The five tools

Each script was read (docstring, arguments, every file write, every network call) and run once in its safe mode on the T1 snapshot:

| Tool | Safety | Network | Implements | Safe-mode run on T1 |
|---|---|---|---|---|
| `skill-loadset` | read-only | no | — | exit 0, 0.17 s, JSON |
| `build-registry` | writes-workspace (`--check` is read-only) | no | `chain.acyclic` | `--check`: exit 0, 0.24 s |
| `vault-health` | read-only | no | `freshness.stale`, `links.resolve` (typed edges) | exit 0, 0.64 s |
| `session-status` | read-only | **yes** | — | `--json`: exit 0, 0.85 s |
| `workspace-harness` | read-only, **except `--stamp`** | no | `tokens.budget` | `--tokens --json`: exit 0, 0.28 s |

A sixth candidate was left out: its docstring names an employer GitHub organization.

## What reading the code found

- **`session-status` says "Read-only" and is, for files.** But it calls GitHub's public API, without credentials, to show CI status on the card. Nothing in its usage text says it uses the network. The manifest says so.
- **`workspace-harness` says "read-only".** It writes a stamp file into a project folder, but only with `--stamp`.
- **Self-tests in two tools write files,** always into a temporary folder.

These are exactly what manifests are for. A person or a scheduler can see what a run does before it runs.

## What the schema can't say

| Gap | Example | Effect today |
|---|---|---|
| **Safety varies by run** | `workspace-harness` (writes only with `--stamp`), `build-registry` (`--check` is read-only) | The manifest must claim the most permissive value, so a read-only run looks like a writing one |
| **Network varies by run** | `session-status` reaches the network only for the card | Same: the whole tool is marked network |
| **Output varies by run** | `--json` switches the output to JSON in three of the five tools | One `output` value for every run |
| **Runs need inputs** | `skill-loadset` needs the request text, and `session-status` needs `--surface` | The manifests use `{prompt}` placeholders the schema doesn't define |

Two definitions also need writing down:

- **A run that writes only to the OS temporary folder still counts as read-only.**
- **`implements` may name a check the tool covers in part.** `vault-health` covers typed edges, one part of `links.resolve`.

## D78 (approved and applied 2026-10-15; additive, so every earlier manifest stays valid)

The five manifests here now use per-run overrides and `params`, and still validate.

- **Each `run` entry may be either a list of arguments (as today) or an object.** The object holds `args`, plus optional `safety`, `network`, `output` and `timeout_s` that override the tool's values for that run.
- **The tool-level `safety` and `network` become the defaults.** A scheduler runs a tool's read-only runs freely and asks before any run that writes.
- **A new `params` map declares each `{placeholder}`,** with a description and whether it's required.
- **The schema's descriptions spell out the two definitions above.**

## A check worth adding later (agents discover, code enforces)

A **manifest-honesty check** compares what a manifest claims with signals in the code:

- network imports or calls (`urllib`, `socket`, `requests`, `gh`, `git push`)
- file writes outside the temporary folder

It flags a mismatch, such as a "read-only" manifest beside a script that writes into the workspace without a run that declares it.

## Applied (2026-10-15, Stage 1 item 6)

These five now live beside their scripts in the workspace's `09-tools/`, with five more. Those copies are the ones the runner reads. Three of the five gained a `check` run for `sy check --tools`. The copies here are the spike's record.
