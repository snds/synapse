---
title: Synapse — Create and import
type: plan
project: 26-synapse
status: draft
updated: 2026-10-14
---

# Create and import

**TL;DR:** Two pipelines meet in the middle.

- **Create** (the generator) goes from your answers to a profile, then to a plan.
- **Import** goes from an existing workspace to an inventory, a baseline of how it behaves today, a deep scan by agents and a cross-domain synthesis, then a plan.

Both produce the same thing: a **workspace plan**, which lists every node, connection and file as a reviewable diff. After you approve it, the same writer creates the files and the same checks and scorecard judge the result. Import never writes into the original.

## The two pipelines

```mermaid
flowchart LR
  subgraph CREATE["Create: the generator"]
    I1["Guided setup or agent interview"] --> P1["Profile: personas, domains, expertise, apps, integrations, preferences"]
    P1 --> R1["Resolver: pick, adapt or write skills for each domain"]
    R1 --> DEF["Apply learned defaults: triggers, uses links, scoped lenses, sealed facts"]
  end
  subgraph IMPORT["Import: the importer and scanner"]
    S1[("Source snapshot: pinned commit, tracked files only, read-only")] --> D1["Discover and inventory: every file typed"]
    D1 --> BASE["Baseline: record today's routing answers"]
    BASE --> PRE["Pre-pass: link graph, rule checks, work packets"]
    PRE --> AS["Deep passes in parallel: every file read, coverage ledgers"]
    AS --> ASM["Assemble: validate, merge, retract false positives"]
    ASM --> SAN["Sanitize gate: raw stays local"]
    SAN --> SYN["Synthesize: cross-domain issues, domain and area map"]
    ASM -.->|"retractions fix the rules"| PRE
    SYN -.->|"repeated findings become checks"| PRE
  end
  DEF --> PLAN["Workspace plan: every node, edge and file, as a diff"]
  SYN --> PLAN
  PLAN --> REV{"You approve?"}
  REV -->|"change it"| PLAN
  REV -->|yes| EMIT["Write files and surface adapters into a new folder"]
  EMIT --> VER["Run every check, the scan and the scorecard"]
  VER --> REP(["Report: scores, gaps, what to fix next"])
```

_Legend: the cylinder is stored data. Rectangles are steps. The diamond is your decision. The rounded box is the end. Dotted arrows are feedback loops that improve the next run._

## The shared middle: the workspace plan

- **A JSON document** listing the intended nodes, edges, files and adapters, each with its source: your answers, an imported file, or an agent finding.
- **Diffable.** The app shows it as a list, as a graph and as a file diff.
- **Replayable.** The same plan always writes the same files, which makes runs repeatable and measurable.

## Create (the generator)

### Steps

| Step | What happens | From `wsx` |
|---|---|---|
| 1. Devices and apps | Detect installed agent apps, list devices | `scan.py`, interview movement M0 |
| 2. Personas | Work, personal or custom, and how each is walled | Movements M1 and M3, `gitscope.py` |
| 3. Domains and expertise | What you work on and how deep you go in each | Movement M2, the per-domain level idea |
| 4. Integrations | Services and accounts per persona | New |
| 5. Preferences | Tone, plain language, ask or proceed | Movement M4 |
| 6. Lifecycle | Session card, batons, schedules, automation level | Movement M5 |
| 7. Resolve | For each domain: pull an existing skill, adapt one, or write one new. Then reconcile overlaps. | `resolver.py`, `registry.py` |
| 8. Plan, review, write, score | The shared middle | `scaffold.py`, `adapters.py`, `bridges.py`, `moc.py` |

**Every generated workspace starts with** permanent IDs, a home for each fact, and views in place of hand-kept lists. Values are stored in standard forms.

### Defaults learned from the first scan

The first deep scan of Sean's workspace showed where real workspaces go wrong ([report](../stage-0/scan-v1-report.md)). Every generated workspace starts out avoiding those problems:

- **Every spoke has triggers,** or is marked as hub-routed and named in its hub's text. Trigger phrases live in `triggers`, never only in the description.
- **No hard prerequisites across domains.** Capabilities come through on-demand `uses` links and shared capability areas (D67).
- **Lenses attach only to the domains they serve.**
- **Project skills carry `metadata.project`,** never a domain hub.
- **Batons hold no permission grants.** Consent is a dated, scoped decision record.
- **Sensitive values are sealed facts** from the first write (D64).
- **One source per doctrine rule.** Superseded notes get a `refutes` edge.
- **Skills stay inside the Agent Skills spec,** with descriptions of 1,024 characters or fewer and lists as text.
- **The Create gate:** a generated workspace must pass the same deep scan with no high or critical findings.

**Without an agent,** steps 1–6 are forms, and step 7 picks from a template library. **With an agent,** steps 1–6 can be an interview, and step 7 can write skills at your level for each domain.

### Patterns from your workspace that every generated workspace gets

These are the **refinements** you asked to carry over. They are general patterns only, never your personal or employer content.

- **Session card on start,** with the baton (live handoff) per project and session fragments folded into a bounded log.
- **Layer 0 routing:** trigger phrases → load chains, foundations first, with lenses after the work.
- **Close-out and self-improve:** checks after producing work, and new checks minted from repeated findings.
- **Domain rigor:** the five-layer stack for any domain (operating model, commands, measurement, load chain, multiple voices).
- **The QA operating model** as a gate before delivery.
- **Persona walls and conduct rules,** for example branch → PR → review for employer repos.
- **Harness with token budgets,** so the workspace never costs more than it gives.
- **Knowledge with freshness dates and memory with typed relations.**
- **Registries you query rather than read whole.**
- **The plain-language rule.**
- **Plan-ahead for multi-step work.**
- **Archive, don't delete,** with provenance.

### Emitting to agent apps

One canonical workspace, with a generated adapter for each app: Claude Code, Cursor, Codex and `AGENTS.md`, Gemini, Windsurf, an MCP runtime, and a paste pack for chat-only tools. Adapters are always regenerated, never edited. This is `wsx`'s degradation ladder, kept: native tools first, then the CLI, then a paste pack.

The [Surface installer](02-architecture.md#9-surface-installer) places these on each device and checks that each app loads them.

## Import (the importer and scanner)

### Safety first

- **The source is never written.** Import copies it to a sandbox folder at a fixed git commit, or uses a git worktree.
- **Imported content is untrusted.** A note can contain text that tries to steer an agent. The scanning agent:
  - runs on the copy
  - has read-only tools and no network beyond its model
  - can only report findings in a fixed format
- **Your workspace's snapshot stays on your Mac.** It is never pushed or shared.

### Stages

This is the pipeline as it actually ran on Sean's workspace on 2026-10-14 ([protocol](../stage-0/scan-protocol-v1.md)).

| Stage | Who | What happens | Output |
|---|---|---|---|
| A. Snapshot | Engine | Export the tracked files at a pinned commit, with no `.git` folder or hooks, read-only | Snapshot + manifest |
| B. Discover and inventory | Engine | Detect the dialect. Apply the layout map. Type every file. Parse frontmatter, links (including to non-markdown files), relations and routes. Assign permanent IDs. Find facts copied by hand. | Inventory, 100% accounted for |
| C. Baseline | Engine | Run the source's own routers on a fixed request set, and record the answers and the fingerprints of their inputs. Run twice to prove the answers are stable. | The routing oracle |
| D. Pre-pass | Engine | Build the link graph. Run rule checks. Compute reachability from the oracle, hub text and lenses. Split the work into packets of about 45–100 files, by domain and hub. | Graph, rule findings, packets |
| E. Deep passes | **Agents, in parallel** | One pass per packet. Read every file, following links out of the packet when judging. Report findings in a fixed schema with quoted evidence. Keep a coverage ledger. Skill packets also propose areas. | Pass results |
| F. Assemble | Engine | Check every ledger covers its packet. Validate findings. Map synonyms. Merge duplicates. Record retractions of rule findings the agents disproved. | All findings, coverage report |
| G. Sanitize gate | Engine | Raw findings stay local. Anything shared is checked against the deny list, and later the sealed-facts store, before it leaves the machine. | A clean summary |
| H. Synthesize | Agent or main session | Find issues that cross domains. Merge the area proposals into one domain and area map. List the decisions a person must make. | Report + domain map |
| I. Review | You | Decide the domain map. Accept, edit or reject fix proposals. | Approved decisions |
| J. Write, verify, score | Engine | Write the new workspace in a new folder. Run every check and the scan. Score against the source and the oracle. | New workspace + scorecard |
| K. Fix back (optional) | You | Send chosen fixes to the original through its own process, for yours a branch and your review | Changes upstream |

### What the first scan taught

| Lesson | Effect on the pipeline |
|---|---|
| Record behavior before changing structure | Stage C (the oracle) gives reachability now and equivalence later. 5,488 requests; two runs byte-identical. |
| Rules miss what agents see, and agents catch rule mistakes | The loop runs both ways. 16 rule findings were retracted and both rules fixed. Repeated agent findings become new rules: 12 proposed. |
| Packets of 45–100 files fit one pass | 11 passes covered 730 files with 100% ledgers, in about 35 minutes of wall time and about 6.1 million agent tokens |
| Agents need a strict contract and still improvise | A fixed output schema, plus synonym mapping in assembly. 24 non-standard fix types were normalized. |
| Raw findings quote sensitive material | The sanitize gate is mandatory, even for a personal workspace |
| The most valuable output is structure, not the defect list | The domain and area map, with its decisions, is a first-class Import output (stage H) |
| Some things deserve their own checks | Code kept inside the vault, permission grants stored in batons, and cross-domain hard prerequisites all become rule checks |

### What the deep scan looks for

The scan considers the whole graph, not one file at a time:

- **Orphans:** nodes nothing points to.
- **Unreachable hubs and foundations:** no route reaches them.
- **Overlapping or duplicate skills.**
- **Hubs without spokes,** and skills in the wrong tier.
- **Missing or inconsistent domain and area tags.**
- **Project content mixed in with domain skills.**
- **Contradictions between doctrine files,** such as a framework against a skill or one memory entry against another.
- **Stale facts:** old dates and superseded decisions still live.
- **Broken load chains, and routing gaps:** common requests with no route.
- **Token hotspots:** files read too often or too large.
- **Wall leaks:** employer text in personal areas.
- **Tools without manifests,** and checks with no owner.
- **Facts copied by hand that disagree,** such as stale statuses, old names and old paths. Each comes with a proposal to make the copies generated views or tracked mentions.
- **Values in local formats** where a standard form belongs, such as "Oct 14" in a field that should hold `2026-10-14`.

**Every finding** carries:

- an ID and a type
- the nodes involved
- **quotes as evidence, with file and line**
- a severity and a confidence
- a proposed fix

### Making sure it really follows every path

- **A coverage ledger.** The scan keeps a record of every node and edge it visits. It isn't finished until it has visited 100% of the inventory, or recorded why it skipped something.
- **Split, then join.** Large workspaces are scanned one domain at a time in parallel. A final cross-domain pass then looks at the whole graph, because many issues only show up between domains.
- **Repeatable.** The same snapshot and the same scan version should produce the same findings. Differences between runs are measured. See [Measurement](05-measurement.md).

### Less agent over time

When the agent finds the same kind of issue more than once, that issue becomes a **deterministic check** in the engine. The scorecard tracks **agent dependence**: the share of findings caught by plain rules. It should rise with each release, so later imports need the agent less.

### How your workspace maps (first draft)

| Your workspace | Model |
|---|---|
| `03-skills/*` | Skills by tier, with domain and area added |
| `01-frameworks/` | Frameworks |
| `08-knowledge/<domain>/` | Knowledge entries in that domain |
| `06-context/memory/` | Memory entries |
| `07-projects/` | Projects with their batons |
| `06-context/sessions/`, `session-log.md` | Sessions |
| `02-shared-references/*.json` | Routes, catalogs and references |
| `09-tools/` | Tools (each needs a `tool.json`) and the checks they implement |
| `00-bootstrap/` | Workspace setup, doctor and adapter sources |
| Root `_*.md` hubs (MOCs) | Views the app regenerates |
| `project-context.md` Active Projects, `project-registry.md` | Generated views of each project's baton, ending hand-copied statuses |
| `.claude/`, `.cursor/`, `.windsurf/` | Generated adapters |
| `05-artifacts/` | Artifacts |
| `_archive/` | Archive, read-only |

## Where `wsx` pieces go

| `wsx` module | Becomes |
|---|---|
| `interview.py` | The Create wizard and the agent interview |
| `profile` (`profile.yaml`) | The profile schema |
| `resolver.py`, `registry.py` | The resolver |
| `scaffold.py`, `adapters.py`, `bridges.py`, `dest.py` | The writer and the surface adapters |
| `examine.py`, `diagnose.py`, `consume.py` | Import stages A and B |
| `restructure.py` | Model migrations |
| `ingest.py` | Consent-gated intake of outside content |
| `reach.py`, `health.py` | Checks |
| `loadset.py`, `dispatch.py` | The router and close-out checks |
| `gitscope.py` | Personas & access |
| `moc.py` | Generated views |
| `mcp_template.py` | The agent bridge, via `workspace_mcp.py` |

`wsx` was archived on 2026-12-30, once the app reached parity ([D293](decisions.md#d293)). Its test runs become part of the measurement corpus.
