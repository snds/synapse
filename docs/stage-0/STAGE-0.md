# Stage 0: Model and map

**Goal:** settle exactly what a workspace is, and see Sean's workspace through that lens, before writing app code. Defined in [the roadmap](../plan/07-roadmap.md#stage-0-model-and-map).

**Started:** 2026-10-14 (Claude Opus 5.5 · Claude Code · Work MBP).

**Exit:**

- Sean approves model v1 and the domain map.
- Baselines are recorded.
- The spikes are answered.

## Status

| # | Deliverable | Status | Evidence or next step |
|---|---|---|---|
| 1 | **Repo** with the plans moved to `docs/` | Done | This repo. The plan is in `docs/plan/`. The workspace keeps the baton at `07-projects/26-synapse/SESSION-STATE.md`. |
| 2 | **T1 sandbox snapshot** of the workspace at a pinned commit | Done | Commit `4e2b6cf`, 2,161 files (1,303 markdown), read-only, local only. See [corpus/README.md](../../corpus/README.md). |
| 3 | **Agent Skills check** | Done (D52, D53 approved) | Validator run on all 308 skills: 0 pass today, 256 pass in the D51 layout, and the other 52 fail only on description length. `aliases` conflicts with Obsidian (D52), and long descriptions are a fix-back (D53). See [skills-ref-check.md](skills-ref-check.md). |
| 4 | **Standards check** for `AGENTS.md`, MCP and `llms.txt` | Done (D69–D74 approved) | 29 standards and libraries checked against primary sources, in one register ([`catalog/standards.json`](../../catalog/standards.json)) with recheck dates. MCP's 2026-07-28 revision, native passkeys, Vaultwarden's missing PRF, unlock and post-quantum `age` change the plan. `scripts/standards-lint.py` checks a workspace deterministically. [standards-check-v1.md](standards-check-v1.md). |
| 5 | **Workspace model v1:** spec plus JSON Schemas for every node type | Done (D54–D62 approved) | [docs/model/model-v1.md](../model/model-v1.md), 20 schemas in `schemas/v1/`, 24 examples. `scripts/check-schemas.py` passes. Proposed decisions D54–D62. |
| 6 | **Facts model and values model** | Draft done (inside 5) | Model v1 §2 (IDs), §6 (values), §7 (facts, markers, grammar), §8 (locale) |
| 7 | **Surface catalog schema** | Done on Mac (Windows pending Sean's PC) | [`catalog/surfaces.json`](../../catalog/surfaces.json): 39 surfaces, 90 read locations, every workspace surface mapped. The probe ([`scripts/surface-probe.py`](../../scripts/surface-probe.py)) checks existence only, never opens configs, and is idempotent. 11 locations are verified on macOS. Windows waits for the PC spikes. [surface-catalog-v1.md](surface-catalog-v1.md). |
| 8 | **Measurement v0** | Done | Coverage 100% and fit ([model-fit-v0.md](model-fit-v0.md)). Routing oracle: 5,488 requests with today's answers, 119/119 workspace cases passing, 9 routing gaps found ([routing-oracle-v0.md](routing-oracle-v0.md)). |
| 9 | **Scan protocol, then the first deep scan** of T1 | Done | 730/730 files covered, 639 findings (16 pre-pass false positives retracted), 0 schema problems. [scan-v1-report.md](scan-v1-report.md). Domain and area map for Sean: [domain-map-proposal-v1.md](domain-map-proposal-v1.md). |
| 10 | **Name ledger as the first fact** | Done | The name's home is [`brand/brand.json`](../../brand/brand.json) (fact `n-v1jhd2e8.name`). [`brand/name-ledger.json`](../../brand/name-ledger.json) lists 43 files across the repo and vault. [`scripts/name-ledger.py`](../../scripts/name-ledger.py) fails on new appearances, identifiers and slot drift, previews a rename, and passes its 9-case self-test. 0 identifiers carry the name. [name-ledger-v1.md](name-ledger-v1.md). |
| 11 | **Refined diagrams** for Create and Import | Done | [Create and import](../plan/04-generator-and-importer.md): Import is now 11 stages as run (snapshot, baseline, pre-pass, parallel passes, assemble, sanitize gate, synthesize). It has two feedback loops, the lessons table, and Create defaults learned from the scan. Measurement metric 20 (scan cost). |
| 12 | **Spikes** | Not started | See below |

## Spikes

| Spike | Question | Needs |
|---|---|---|
| Editor round trip | Can CodeMirror 6 open and save T1 files without changing a byte? | Node (installed) |
| Index speed | Can the index read all of T1 in under 3 seconds? | Rust (installed) |
| 3D graph | Is the 3D graph smooth at 2,000 nodes on the Windows PC? | **Sean's Windows PC** |
| File watcher with Obsidian Linter | Do they fight over the same file? | Obsidian on the Work MBP |
| Tool manifests | Write `tool.json` for five existing tools | — |
| Touch ID and Windows Hello unlock | Can a Tauri app unlock keys with each? Mac: keychain items that require Touch ID. Windows: compare a Hello passkey with PRF, the Hello signature and the new key-exchange call (D72). | **Sean's Windows PC** for Hello; a signed Mac build |
| Passkey recovery (PRF) | Does native PRF give the same key on Mac and Windows, from a platform passkey and a YubiKey? (D70, D71) | **Apple Developer Program** (signed app with an associated domain), **Sean's Windows PC**, **his YubiKey** (firmware 5.2 or later; 5.8+ for one-touch setup), and `id.snds-server.com` for the association file (D75, D76) |
| Sealed-note format | Is `age` (through the Rust `rage` library) workable for sealed notes, with a PRF key as a custom recipient? Post-quantum waits for rage 0.13 (D73). | Rust (installed) |

## Order of work

1. ~~Model v1 draft (item 5, with 6 inside it).~~ Done, in review.
2. ~~Measurement v0: coverage, fit and the routing oracle (item 8).~~ Done.
3. ~~Scan protocol, then the first deep scan (item 9).~~ Done.
4. ~~Sean reviews the domain map.~~ Approved (D68), with cross-domain access (D67).
5. Spikes, in parallel where they don't need Sean's hardware.

## Needs from Sean

- Time on the Windows PC for the Hello and 3D graph spikes, and one surface probe run (item 7).
- A YubiKey, if you want that recovery option tested.
- ~~The identity host~~ **Done 2026-10-15.** `id.snds-server.com` (D75) is live on Cloudflare Pages with an Access Bypass policy. Checked from outside: 200 with no redirect, `noindex` header applied, and `/.well-known/` returns a plain 404 with no login. See [site/id/README.md](../../site/id/README.md).
