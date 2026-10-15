# Stage 0 item 8: routing oracle v0

**Built:** 2026-10-14 from the T1 snapshot (workspace commit `4e2b6cf`) with [`scripts/build-routing-oracle.py`](../../scripts/build-routing-oracle.py).

**What it is:** today's exact routing answers for a fixed set of 5,488 requests. When Synapse's own router exists, it must give the same answers. That is metric 4, routing equivalence, in [the measurement plan](../plan/05-measurement.md).

**The oracle itself stays local,** at `~/Projects/synapse-sandbox/routing-oracle-t1@4e2b6cf.jsonl`. It holds Sean's trigger phrases, some of which name the employer. This summary contains none.

## What it captures

For every request, it records the answers of the workspace's own two routers, run against the snapshot only:

| Router | Answers recorded |
|---|---|
| `skill-loadset.py` → `load_set()` | Matched skills, the ordered load chain (foundations first), suggestions, after-work lenses |
| `prompt_route.py` → `collect()` and `followthrough_lines()` | The Layer 0 hint lines (curated routes, knowledge hints, registry triggers, knowledge-index triggers), with tier caps and longest-match suppression, plus produce follow-through |

**Not captured:** the lexical fallback (`vault-retrieve.py` full-text search). It is search-based, so it's measured separately.

**Each oracle also records fingerprints** (SHA-256) of every input: the registry, `trigger-routes.json`, `knowledge-hints.json`, `08-knowledge/_INDEX.md`, the two router scripts and the routing cases. A later comparison knows exactly which inputs it is measuring against.

## The request set (5,488)

| Source | Requests | How |
|---|---|---|
| Skill triggers | 3,100 | 1,550 phrases, each bare and inside the carrier sentence "Request for help with: …" |
| Knowledge-index triggers | 1,282 | 641 phrases, bare and in the carrier |
| Curated routes | 630 | 315 phrases, bare and in the carrier |
| Knowledge hints | 326 | 163 phrases, bare and in the carrier |
| Workspace routing cases | 119 | `02-shared-references/skill-routing-cases.jsonl`, with their expected and forbidden skills |
| Edge cases | 31 | [`corpus/routing/edge-cases.jsonl`](../../corpus/routing/edge-cases.jsonl): realistic requests, the AGENTS.md worked example, and three requests that should route nothing |

**Why the carrier sentence:** the hint router skips any request with fewer than two words of four or more letters, so a bare `audit` returns no hints. Recording both forms captures that rule and the real matching behavior. The builder checks that the carrier sentence routes nothing on its own.

## Baseline results

| Measure | Result |
|---|---|
| Workspace routing cases passing (expected skills present, forbidden ones absent) | **119 / 119** |
| Skill triggers that load their own skill (in the carrier) | **1,550 / 1,550** |
| Trigger phrases that route nothing (in the carrier) | 0 |
| Requests with a load chain | 4,050 |
| Load chain length | mean 2.83, max 14 |
| Trigger phrases matching 4 or more skills | 6 |
| Two runs of the builder | Byte-identical |

## Findings (fix-back and design inputs)

1. **Routing gaps in realistic requests.** 9 of the 28 realistic edge cases route to no skill and no hint:
   - "design an onboarding flow for new users"
   - "plan the next sprint for the team"
   - "fix the failing CI build"
   - "3D lighting setup for a product render"
   - "explain this shader code and its lighting model"
   - "analyze this CSV for outliers and trends"
   - "write a product requirements doc for the import feature"
   - "turn these notes into a slide deck"
   - "help me debug a memory leak in the React app"

   Today these fall through to the lexical search. Skills exist for most of these areas, so the gap is in their trigger phrases. The first deep scan (item 9) should propose triggers for each.
2. **The two routers disagree on short requests.** Of 2,669 bare trigger phrases, 968 produce no hints because they are too short for the hint router. For 710 of those, `skill-loadset.py` still matches skills. A two-word request can get a load chain but no hints. Synapse's router should apply one rule to both, and the oracle will show the change when it does.
3. **The longest load chain is 14 skills, across five domains.** The trigger "aerial perspective" pulls game, imaging, science, data and vision foundations plus nine more skills. It's a token hotspot and a candidate for the domain-and-area review.
4. **Six trigger phrases match four or more skills:** `component set`, `series contrast`, `contrast-color`, `atmospheric scattering`, `simultaneous contrast`, `flowchart in figma`. These are overlap candidates for the domain map.
5. **Lens load:** `qa` runs after 725 requests and `a11y-visual` after 363. Two lenses carry most of the close-out work.

## Determinism

The builder ran twice on the same snapshot. **The two oracles are byte-identical.** Today's routers are deterministic for this request set, so any later difference comes from a change in inputs or code, not noise.

## How to rebuild

```text
python3 scripts/build-routing-oracle.py <workspace-dir> <out.jsonl> [<summary.json>]
```

It takes about 5 minutes for 5,488 requests. Write `<out.jsonl>` outside the repo when the workspace is Sean's.

## How to replay it against `sy-route`

```text
SY_ORACLE=<oracle.jsonl> cargo test --release -p sy-route --test oracle -- --ignored --nocapture
```

The test reads the snapshot the oracle's first line names (`SY_ORACLE_BRAIN` overrides it), checks the snapshot's inputs against the oracle's fingerprints, and compares every field of every request. It prints request IDs only, never phrases. First result (2026-10-15): 5,488 / 5,488 identical, 0.79 ms for the slowest answer. See [Stage 1, item 4](../stage-1/STAGE-1.md).
