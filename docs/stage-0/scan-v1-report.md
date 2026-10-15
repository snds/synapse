# First deep scan: report (scan t1-4e2b6cf-v1)

**Run:** 2026-10-14, on the T1 snapshot (workspace commit `4e2b6cf`), following [scan protocol v1](scan-protocol-v1.md).

**How it ran:**

1. **A deterministic pre-pass:** [`scripts/scan-prepass.py`](../../scripts/scan-prepass.py).
2. **11 read-only agent passes in parallel.**
3. **Assembly:** [`scripts/scan-assemble.py`](../../scripts/scan-assemble.py).

**Raw findings stay local** at `~/Projects/synapse-sandbox/scan-t1@4e2b6cf-v1/`, because many quote employer details. This report names no employer.

## Results at a glance

| Measure | Result |
|---|---|
| Files assigned to passes | 730 (every skill, framework, knowledge entry, memory, reference, context file, project README and baton, and tool) |
| Coverage | **730 / 730 (100%)**. Every pass's ledger covered its packet. |
| Findings | **639**: 184 from the pre-pass, 455 from agents |
| Retracted | 16 pre-pass findings, shown false by the agents (see below) |
| Schema problems | 0. Every finding validates against `finding.schema.json`. |
| Injection attempts | None malicious. One finding flags permission grants stored as text in batons (see theme 6). |

**By severity:**

| Critical | High | Medium | Low | Info |
|---|---|---|---|---|
| 8 | 85 | 260 | 287 | 15 |

**By category (top 12):**

| Category | Count |
|---|---|
| contradiction | 70 |
| quality | 65 |
| stale | 64 |
| orphan | 62 |
| description-length | 52 |
| doctrine-drift | 45 |
| overlap | 44 |
| routing-gap | 38 |
| wrong-tier | 35 |
| token-hotspot | 25 |
| duplicate | 22 |
| project-mixed | 22 |

## The themes

### 1. Sensitive material in a public repo (deferred by D63 and D65)

- **Employer specifics** (internal hostnames, design-file keys, private repo names, PR and ticket references, product plans) sit in about 56 tracked files: skills, knowledge, memory, context and batons.
- **Separately,** about 250 files of private app code and third-party Flash captures are tracked.
- **Sean's decision:** keep building in public now, and clean up after Stage 3 using sealed facts (D64).

**Two items are worth doing now regardless,** because they are cheap and don't touch the repo:

- **Rotate the API key** that a memory note says "still needs rotating".
- **Review Google Drive link sharing** for the personal files that note describes.

### 2. Routing misses whole areas

- **Missing triggers.** Most spokes have no `triggers` field. In the engineering, data and product domains, 56 of 78 skills have none. Several keep their trigger phrases only in description prose, which the router doesn't read.
- **Chains only go upward.** Broad words land on foundations, whose load chain is just themselves, so those requests never reach a hub or spoke. Together with the missing triggers, that is the root cause of the 9 routing gaps.
- **One-word triggers misfire:**
  - "give the CTA more visual prominence" loads a 12-skill astrophysics chain
  - "sort this table" loads object detection
  - "star rating component" loads astrophysics

### 3. Doctrine contradictions without a winner

- **Two contrast rules:** APCA first versus WCAG first, with nothing to say which wins.
- **Opposite hover and selected models** in two core color entries.
- **No-self-merge rules** contradicted by later amendments.
- **Whether employer content may live in the vault.**
- **When MEMORY and the knowledge index load.**
- **The `refutes` edge is barely used:** there is only one in all of memory, and it points at a note that is now current.

### 4. Skills that teach banned methods

- **Baked hover and state colors,** and colored, top-left shadows, against the elevation and hover decisions.
- **Hand-built Figma shapes,** against a standing wall.
- **Spokes that delete and recreate** design-system variables and styles.
- **A statistics spoke** that misreads a p-value as "97% confident".
- **WCAG 2.2 success criteria misnumbered** in four skills.
- **A rendering spoke** that names a Three.js constant that doesn't exist.
- **A vendored pack** that contradicts workspace doctrine, with no override table.

### 5. Workspace operations have drifted from AGENTS.md

- **Six workspace skills hand-order the rebuild generators.** AGENTS.md says `nightly.py` owns that order.
- **The end protocol skips the Live handoff,** and stages a fixed path list that leaves out `07-projects` and `09-tools`.
- **Bootstrap and reconcile still append to `session-log.md` by hand.**
- **The create-a-skill flow skips framework 13.**
- **The session-state spec promises automation that doesn't exist.**

### 6. Consent stored as text

- **Two batons hold standing permissions:** self-merge in an employer repo, and push to the public repo.
- **Every later agent reads the baton first,** and could treat those lines as Sean's consent.
- **Proposed check:** a baton lint that flags permission phrases and asks for a dated, scoped decision record instead.

### 7. Structure: hubs, tiers and projects

- **One design-systems area has four or five competing hubs.**
- **The icon-font network has no single owner.**
- **25 specialists say cross-cutting while naming a hub,** for example the sec-* and a11y-* spokes.
- **Three foundations act as hubs.**
- **Project skills are filed as domain hubs:** Legion, Omni, Material Symbols.
- **Five `gen-*` skills and three icon-font spokes are referenced but don't exist.**

The domain and area proposal resolves most of this: [domain-map-proposal-v1.md](domain-map-proposal-v1.md).

### 8. Cost and freshness

- **The longest chain is about 23k tokens** for one sky-rendering request (14 skills, of which 4–5 are needed).
- **Lens over-reach.** `qa` runs as a lens on 16 skills and after about 725 requests, including backend work it disclaims. Its detector checks no interface.
- **Large knowledge clusters** take about 37k tokens for 13 entries.
- **Stale batons.** The Legion baton is four months behind its own registry.
- **A baton the start card never shows,** with uncommitted work at risk.

## Retracted pre-pass findings (16)

| Ids | Why | Caught by |
|---|---|---|
| 0168–0180 | Knowledge entries flagged unreachable are routed by `knowledge-hints.json`. The pre-pass only checked `_INDEX.md`. | p8 |
| 0059–0061 | Links flagged dangling point at `.yaml` files. The resolver only indexed markdown. | p3 |

**Both pre-pass rules are fixed** in the scripts for the next run. Retractions are recorded in `retractions.json` and kept in `findings-retracted.jsonl`, not deleted.

## Agents discover, code enforces: proposed new checks

Each of these recurring agent findings can become a deterministic check, so the next import needs the agent less:

| Proposed check | From |
|---|---|
| Baton permission-phrase lint | Theme 6 |
| Referenced skills that don't exist (in manifests, bodies and spoke lists) | `gen-*`, icon-font spokes |
| A hub declared in the body that differs from frontmatter | the `fw-*` skills |
| Routing phrases in a description but no `triggers` field | Theme 2 |
| One-word trigger misfire: run a fixed set of everyday prompts through the router and flag loads from unrelated domains | Theme 2 |
| Cross-domain hard prerequisites (a skill hard-loading another domain's foundation) | Chain cost |
| Lens scope: a lens attached to skills in a domain its own text disclaims | `qa` |
| Hand-ordered generator steps in skills | Theme 5 |
| WCAG criterion numbers against the published 2.2 table | Theme 4 |
| Hard-coded per-device home paths in always-loaded files | context files |
| `refutes` sanity (a refuted note newer than its refuter) | Theme 3 |
| Sensitive-term guard from the sealed-facts store (D64) | Theme 1 |

## What happens next

1. **Sean reviews** [the domain and area map](domain-map-proposal-v1.md), the main input to model migration and Create.
2. **The findings feed the fix-back track.** They are grouped as proposals and applied to the workspace only with Sean's approval. Sensitive-data items wait for D65.
3. **Stage 0 item 11:** refine the Create and Import diagrams with what this scan taught.
