# Stage 1: Core engine and CLI

**Goal:** an engine that understands your workspace as well as today's scripts do, then better. The goal comes from the [roadmap](../plan/07-roadmap.md#stage-1-core-engine-and-cli). Size: 6–8 focused weeks.

**Status:** started 2026-10-15. **Item 1 done:** Cargo workspace (`4f1eebb`), and the first CI run is green on Linux checks plus macOS and Windows tests. **Item 2 done** (2026-10-15): offline schema validation (all 25 schemas; every example and data file agrees with `check-schemas.py`), the ID generator, standard value forms, node types and edges, the layout classifier (matches Python on 323 committed samples and all 2,161 T1 files), and TypeScript types generated into `app/src/generated` (CI fails if they go stale). **Item 3 done** (2026-10-15): `sy-index` walks the workspace (respecting `.gitignore`), classifies every file by the layout map, parses frontmatter, links, typed edges, titles and IDs, and stores them in SQLite with FTS5, in the app's data folder.
- **Updates are incremental:** files are re-read only when their size or modified time changes, then confirmed by hash. Moves are found by ID, and deletions are removed.
- **Invalid YAML is recorded as an issue,** never a crash.
- **Nested repositories are boundaries (D86).**
- **Measured:**
  - T1: a full index in 0.83–0.94 s (E3 target: under 3 s), and a no-change refresh in about 0.1 s. 100% of 2,161 files are accounted for, matching Stage 0's counts.
  - The live workspace: 1,900 files, 100% accounted for, a no-change refresh in 0.13 s. One nested repository is recorded and not indexed.
  - A one-file update stays under 100 ms in tests (E4).
- **`sy index` works.** Stage 0 is done except three spikes that wait for the Windows PC or the Apple Developer membership. None of those blocks Stage 1.
- **The app shell reads the real index (D85, 2026-10-15).** See the track below.
- **Item 4 done (2026-10-15):** `sy-route` and `sy route`. Details under item 4.
- **Item 5 in progress (2026-10-15):** the check engine, `sy check`, all eleven Rust checks (the last, `names.ledger`, with item 7), and every rule of today's link and integrity validators. Details under item 5.
- **Item 6 done (2026-10-15):** the tool runner, `sy tool list|run`, `sy check --tools`, and manifests for ten of today's tools in the workspace. Details under item 6.
- **The interface moved onto Unicron (D89, D90), merged as snds/synapse#1.**
- **Item 7 in progress (2026-10-15):** E7 is met; the name ledger runs in the engine (`sy names`), and the general facts engine reads fact homes, slots and views (`sy facts`). Details under item 7.
- **Item 8 done (2026-10-15):** the writer (`sy-write`); E6 met. Details under item 8. Next: item 9 (the `sy` CLI).

## Parallel track: the app shell (D85)

**Engine first, app joins early.** Once item 2 (model types) lands, the Stage 2 app shell starts beside the remaining Stage 1 items. It builds on the [UI prototype](../../app/README.md):

- **The Tauri 2 wrapper,** with Fontface's title-bar handling.
- **TanStack Router** for the places, deep links and filters.
- **Components from the shared Unicron design system (D89, D90).** Moved 2026-10-15: `@unicron/ui` and `@unicron/tokens` 0.1.0, Synapse's app-extension layer, and the `dsa` ratchet in CI. Details in [app/README.md](../../app/README.md). The title bar follows Fontface's macOS pattern.
- **Generated types.** TypeScript types are generated from `sy-model`'s Rust types, so the screens use the engine's real shapes, not fixtures.

The screens fill in as each engine item lands: Home and Health with the index and checks, routing with the router.

**Shell done (2026-10-15):**

- **`app/src-tauri` (crate `sy-app`)** wraps the interface. The bundle's visible name comes from the brand file at build time (`npm run tauri`), and the window title at startup (D37).
- **One engine command, `overview`.** It refreshes the index off the main thread and returns the report, the coverage and the issues the index finds. Its TypeScript types are generated, like `sy-model`'s and `sy-index`'s.
- **Routes:** Home (`#/`) and Health (`#/health`) keep their selection and filter in the address. The places not built yet each have an address and say so.
- **Data:** one cached query, refreshed on request or after 30 s. In a plain browser the same shapes come from sample data. Every section the engine doesn't feed yet is marked "Sample".
- **Synapse's own title bar,** on Fontface's macOS pattern: the 52px top row moves the window, the window buttons sit in the rail's top row, and full screen is handled.
- **Checked:**
  - In a browser: routes, filters, selection surviving a reload, typing straight into the palette, and no console errors.
  - In the bundled app: the interface reached the engine and got the live workspace back (1,900 files and 2 issues in 220 ms), matching `sy index`.
- **Not yet:** a double-click on the title bar always zooms. Fontface follows the macOS setting, but reading it takes an `unsafe` call, which this repo forbids.

## Exit tests

The stage is done when all of these pass on the pinned snapshot and on Windows CI:

| # | Test | Measure | Target |
|---|---|---|---|
| E1 | **Validator parity** | Issues today's validators find on the snapshot that `sy check` also finds | 100%. Every difference is explained. |
| E2 | **Routing equivalence** | `sy route` against the routing oracle (5,488 requests) | 100% identical load sets |
| E3 | **Full index** | Time to index the snapshot from nothing | under 3 s (the spike did 0.6 s) |
| E4 | **One-file update** | Time from a file change to an updated index | under 100 ms |
| E5 | **Load-set answer** | Time for `sy route` once the index is warm | under 50 ms |
| E6 | **Byte safety** | Files the writer touches that change outside the intended edit | 0, on the snapshot and the edge-case corpus |
| E7 | **Name ledger in the engine** | `sy check` reproduces `scripts/name-ledger.py` | identical results |
| E8 | **Windows** | The whole test suite on Windows CI | passes |

Plus the usual "done means": security review updated, clean uninstall (the index is a rebuildable cache), and docs that match the build. Signed releases start in Stage 2, with the app.

## What Stage 0 already settled

| From | Settled | Used by |
|---|---|---|
| [Model v1](../model/model-v1.md) and 25 schemas | Node types, edges, IDs, values, facts, checks, tools | Every crate |
| [Index spike](../../spikes/index-speed/RESULT.md) | `ignore` + `rayon` + `serde-saphyr` + `pulldown-cmark` + SQLite FTS5 is fast enough: 0.6 s for all of T1 | 2, 3 |
| [Editor spike](../../spikes/editor-roundtrip/RESULT.md) | Five byte-safety rules: own line ending, save via `sliceDoc`, no lossy decoding, no silent normalizing, skip unchanged writes | 8, and the app in Stage 2 |
| [Watcher spike](../../spikes/watch-guard/RESULT.md) | Six writer rules: atomic write, compare and swap, quiet period, Linter-clean output, skip unchanged, watch the editor's settings | 8 |
| [Tool manifests](../../spikes/tool-manifests/RESULT.md) and D78 | Per-run safety, network, output and parameters | 6 |
| [Standards check](../stage-0/standards-check-v1.md), D74 | Portable YAML, CommonMark plus GitHub's extensions, JSON Schema 2020-12 offline | 2, 5, 8 |
| [Routing oracle](../stage-0/routing-oracle-v0.md) | 5,488 requests with today's answers | 4 |
| [Name ledger](../stage-0/name-ledger-v1.md) | The first fact, and its classifier | 7 |

## Work items

| # | Item | Crate | Depends on | Size (days) |
|---|---|---|---|---|
| 1 | **Scaffold and CI** | all | — | 2 |
| 2 | **Model types** | `sy-model` | 1 | 4 |
| 3 | **Parser and index** | `sy-index` | 2 | 7 |
| 4 | **Router** | `sy-route` | 3 | 5 |
| 5 | **Built-in checks** | `sy-check` | 3 | 8 |
| 6 | **Tool runner** | `sy-check` | 2 | 4 |
| 7 | **Facts engine** | `sy-index` + `sy-write` | 3, 8 | 6 |
| 8 | **Writer and proposals** | `sy-write` | 2 | 6 |
| 9 | **The `sy` CLI** | `sy` | 4–8 | 3 |
| 10 | **Corpus, parity harness and scorecards** | `corpus/`, `scripts/` | 3 | 4 |
| 11 | **Security review (stage start)** | docs | — | 1 |
| | **Total** | | | **50 days, about 7 weeks of building with agent help** |

```mermaid
flowchart LR
  I1["1 Scaffold + CI"] --> I2["2 Model types"]
  I2 --> I3["3 Parser + index"]
  I2 --> I6["6 Tool runner"]
  I2 --> I8["8 Writer"]
  I3 --> I4["4 Router"]
  I3 --> I5["5 Checks"]
  I3 --> I10["10 Parity harness"]
  I3 --> I7["7 Facts"]
  I8 --> I7
  I4 --> I9["9 sy CLI"]
  I5 --> I9
  I6 --> I9
  I7 --> I9
```

_Arrows mean "needs". Items 4, 5, 6 and 8 can run in parallel once their inputs exist._

### 1. Scaffold and CI

- **A Cargo workspace under `crates/`,** as the architecture lays out. Pin the toolchain in `rust-toolchain.toml`.
- **GitHub Actions on macOS and Windows from the first commit:**
  - `cargo test`
  - `check-schemas.py`
  - the name ledger (repo only)
  - the spikes' synthetic tests
- **Windows CI catches path, line-ending and file-event differences** long before the PC spikes.
- **CI never sees the T1 snapshot.** It runs on the committed synthetic corpus only.

### 2. Model types (`sy-model`)

- **Rust types for every node type and edge in model v1,** with generic fields kept so nothing is lost.
- **The layout-map loader** for dialects such as `snds-workspace.layout.json`.
- **IDs (D59):** a generator, a validator and a collision check.
- **Value forms (§6):** typed parsing of dates, money, numbers, locales and versions.
- **Schema validation with the `jsonschema` crate** (pinned exactly). The repo's schemas are embedded, and `$ref` never fetches from the network.
- **Test:** every schema example loads and validates the same way `check-schemas.py` says.

### 3. Parser and index (`sy-index`)

- **The spike's pipeline becomes a library:** walk, read, parse, classify by the layout map, and extract links and edges.
- **Coverage:** every file is typed or excluded with a reason (`coverage.accounted`).
- **IDs are read, never written here.** A file without an ID is reported, and the writer adds IDs through a proposal.
- **Moves:** a known ID at a new path, with the old path gone, is a move.
- **Storage:**
  - SQLite in the app's data folder (`~/Library/Application Support/design.snds.sy`, `%LOCALAPPDATA%\snds\sy`), never in the workspace.
  - Tables: nodes, edges, facts, mentions, check results, runs.
  - Full-text search with FTS5.
- **Updates are incremental,** keyed by modified time and hash. This is what E4 measures.
- **Invalid YAML is an issue, never a crash.** The index spike found 4 such files in the workspace, and they are now fixed.

### 4. Router (`sy-route`)

- **A port of `skill-loadset.py` and Layer 0 routing:** trigger routes, knowledge hints, load chains, suggestions and lenses.
- **Inputs:** the registry or skill frontmatter, read once and kept in memory.
- **Gate:** E2 (100% on the oracle) and E5 (under 50 ms). The 9 known routing gaps stay gaps. Fixing them is fix-back work, not router work.

**Done (2026-10-15):**

- **`sy-route` ports both routers rule for rule:**
  - whole-word matching, with one-letter triggers ignored
  - the inputs' own order
  - the two-long-words rule for hints
  - longest-match suppression, which never removes curated routes
  - per-tier caps, and one line per target file
  - template expansion, knowledge-index `Triggers:` lists, and the close-out or miss follow-through
- **Inputs are read once** (registry, curated routes, knowledge hints, knowledge index). A missing input routes nothing and is reported as a warning.
- **Not ported:** the lexical fallback. It's full-text search, which the index already does (FTS5).
- **`sy route <workspace> "<request>" [--json]`** prints the load set, related skills, lenses and hints. It reproduces the AGENTS.md worked example exactly.
- **E2: 5,488 / 5,488 identical,** in every field the oracle records: matched skills, load chain, suggestions, lenses, hint lines, hits, unique targets, whether Layer 0 fired, and follow-through. The test (`crates/sy-route/tests/oracle.rs`) first checks the snapshot's inputs against the oracle's fingerprints, and prints request IDs only.
- **E5: 0.34 ms per answer on average and 0.79 ms at most** (release build), against a 50 ms target. Loading the 308-skill registry takes 14–18 ms.
- **The test catches breakage.** Setting the registry cap to 1 made exactly the 70 requests with two registry hints fail.
- **Finding:** the oracle barely exercises the caps. No request has more than two registry hints, and only 2 of 5,488 reach any tier's cap. The unit tests cover the caps and the "dropped" line, and a later oracle should add requests that fill a tier.
- **A live rebuild of the oracle also matched 100%,** but every routing input was byte-identical to the T1 snapshot, so that run confirms no drift rather than adding coverage.
- **TypeScript types** for the router's answers (`Route`, `LoadSet`, `Hints`, `Hit`) are generated for the app's "What will this request load?".

### 5. Built-in checks (`sy-check`)

- **Model §12 checks, written in Rust:**
  - `structure.schema`, `identity.present` and `identity.unique`
  - `links.resolve`, `chain.acyclic`
  - `skills.spec` and `skills.description-length`
  - `values.standard-form` and `frontmatter.portable`
  - `coverage.accounted`
  - `names.ledger`, together with item 7
- **The rest are wrapped through tool manifests:**
  - `walls.persona-content`
  - `secrets.none`
  - `generated.untouched`
  - `tokens.budget`
  - `freshness.stale`

  Today's tools stay the source of truth for these, and are run by item 6.
- **Gate:** E1 parity, measured by item 10.

**Progress (2026-10-15):**

- **`sy-check` runs over the index:**
  - Its issues use the finding schema's shape: severity, category, files, summary, fix and fix kind, plus a count.
  - Health shows the same issues (D84). The app's `overview` command now runs the checks.
- **Built so far:**
  - `coverage.accounted`, with `coverage.should-move` for nested repositories (D86)
  - `structure.schema`: unreadable frontmatter, and frontmatter against its node type's schema
  - `identity.present` and `identity.unique`
  - `skills.spec`: the official validator's rules (`skills-ref` 0.1.0), plus the `aliases` exception (D52)
  - `skills.description-length`
  - `chain.acyclic`: cycles over prerequisites and hubs, walked as `build-registry.py` walks them
  - `frontmatter.portable` (D74): YAML 1.1 retyped values, unquoted versions and wikilinks, tabs and duplicate keys, ported from `standards-lint.py`
  - `links.resolve`: wikilinks, Related targets and skill-edge names
  - `values.standard-form`: date fields (`created`, `updated`, `as_of`, `date`, `*_date`) hold a date or an offset date-time, and locale fields a BCP 47 tag. Money, numbers and durations wait until the schemas mark their fields.
  - Ported from `validate-integrity.py` and `validate-links.py` (model §12's second table): `links.reciprocal`, `lifecycle.superseded`, `quality.scaffold`, `quality.stub-marker`, `skills.thin-description`, `skills.foundation-link`
- **Before migration (D88),** each rule that exists only in model v1 is one grouped "migration pending" issue with a count. Real defects keep their full severity.
- **`sy check <workspace> --layout <file> [--json] [--all]`** exits 1 when it finds a critical or high issue.
- **On the T1 snapshot,** the counts match what's known:
  - 52 descriptions over 1,024 characters (D53)
  - 308 skills with inline lists, the same 308 the official validator rejects
  - 5 unreadable frontmatter blocks, one of them a template
  - No cycles and no duplicate IDs
  - Migration pending: 1,016 nodes without an ID, 344 skills with top-level custom fields, 932 files not yet on the v3 schemas
- **`frontmatter.portable` matches `standards-lint.py` on T1 exactly** (`crates/sy-check/tests/t1_parity.rs`):
  - 1,013 files with frontmatter
  - Identical hit totals and file lists for every frontmatter rule: 677 bare dates, 1,415 inline lists, 7 unquoted versions, 3 unquoted wikilinks
  - It reports exactly those 10 files. Breaking the version rule on purpose fails the test.
  - The live workspace has none: the fix-backs cleared them.
- **The link and integrity rules match today's tools:**
  - On the live workspace, both Python tools and `sy check` find nothing.
  - [`scripts/integrity-parity.py`](../../scripts/integrity-parity.py) clones a workspace and plants every kind of defect, then runs both. Result: 39 of 39 findings identical, covering 27 dangling links, 5 missing reciprocals, 2 superseded, and one each of scaffold, stub marker, thin description, name versus folder, and foundation link.
  - Links resolve against git's tracked files when the workspace is a git repository, as the Python tools do. Scanning stays within the index (D86).
- **`values.standard-form`:** none on T1 or the live workspace. Templates are skipped (the same names `validate-integrity.py` treats as templates), because their placeholders aren't values yet.
- **Known differences, explained (for E1):**
  - Links inside a nested repository's files aren't checked. The Python tool checks the ones git tracks, but D86 makes those files a separate project.
  - A file tracked despite a `.gitignore` rule isn't indexed, so its own links aren't checked. The live workspace has one.
  - `skills.spec` reads the parsed `name`. `validate-integrity.py` reads the raw text after `name:`, so it would also flag a quoted name.
- **On the live workspace:** 52 high (the D53 descriptions), 1 medium (the nested repository) and 5 info. Refreshing and checking takes about 0.2 s.
- **`names.ledger`** is built with item 7: `sy names`, E7.

### 6. Tool runner (in `sy-check` for now)

- **It reads `tool.json` (D78), fills `{params}`, applies each run's timeout, and collects JSON, a text report or an exit code as check results.**
- **Safety is enforced:**
  - Read-only runs go ahead freely.
  - A run that writes needs `--allow-write`.
  - Network use is shown.
- **Manifests for the wrapped tools** come first: about 10–15 of the validators. The five from the spike are already written.
- **The manifest-honesty check** compares each manifest's claims with network and write signals in its script.
- **Trust:** the runner executes only tools from the person's own workspaces. A tool inside an imported or third-party workspace never runs before review. That's a Stage 3 rule, decided here.

**Done (2026-10-15):**

- **`sy-check/tools`:**
  - It reads every `*.tool.json` and `tool.json` and validates it against `tool.schema.json`. A broken manifest is a `structure.schema` issue.
  - It resolves a named run with the run's overrides (D78) and fills `{params}`. A required parameter without a value, or a placeholder the manifest doesn't declare, stops the run.
  - It runs the script with its language's interpreter, from the workspace root. Output is read on separate threads, and the run stops at its timeout.
  - It collects the exit code, the text and parsed JSON.
- **Safety is enforced in the library, not left to callers:**
  - A run that writes needs `allow_write`.
  - Nothing runs unless the caller marks the workspace as the person's own (D80).
  - Network use shows in every plan and result.
- **`sy tool list` and `sy tool run <workspace> <tool> [<run>] --param name=value [--allow-write]`.** The command line counts the workspaces you name as yours.
- **`sy check --tools`** also runs each checking tool's `check` run, or its `default`, but only a run that's read-only, offline and needs no input. A failed run becomes an issue under each check the tool implements.
- **New checks:**
  - `tools.manifest`: every script has a manifest. It's a model v1 rule, so before migration it's one grouped item (D88).
  - `tools.manifest-honesty`: a manifest that claims no network or no writes, beside a script with network calls or file writes. When the script uses the temporary folder, it's only a hint.
- **Manifests for ten of today's tools**, written beside the scripts in the workspace's `09-tools/`:
  - the spike's five: `build-registry`, `session-status`, `skill-loadset`, `vault-health`, `workspace-harness`. Three of them gained a `check` run.
  - five more: `validate-integrity`, `validate-links`, `validate-workspace`, `check-secrets` and `build-local-skill-plugin`
  - Each was written from the script's own arguments, writes and network calls. The descriptions are generic, with no employer names.
  - The workspace's allow-list now tracks `09-tools/*.tool.json`.
  - Left out for now: `wall_guard`, a per-action hook rather than a scan; `closure`, which closes sessions; and `token-audit`, which audits a design-token source.
- **On the live workspace:**
  - `sy check --tools` runs seven checking tools in about 4 s, and all pass.
  - Honesty gives one hint: `session-status` writes only in its self-test's temporary folder.
  - 62 scripts have no manifest yet, shown as one grouped item.
  - A writing run (`build-registry build`) is refused without `--allow-write`.
- **Tests** run real scripts: JSON output, a failing check run, a run stopped at a one-second timeout, a missing manifest and a dishonest one.

### 7. Facts engine

- **Fact homes:**
  - frontmatter fields
  - baton bullets (D57)
  - JSON fields such as `brand.json`
- **Views** come from `views.json` definitions, and **slots** from inline markers.
- **Tracked mentions** are found by the index.
- **Impact review:** for a changed fact, list every view, slot and mention, with what will happen to each, exactly as `name-ledger.py --rename` does today.
- **Drift check:** slots and views that disagree with their home.
- **Updates go through the writer as proposals.**
- **Gate:** E7. The name ledger's results come out of the engine.

**Progress (2026-10-15):**

- **E7 met.** `sy-check/names` ports `scripts/name-ledger.py` rule for rule:
  - The four classifiers: Markdown (fences, inline code, `## History`, `sy:pinned`, decision rows, slots), JSON (keys and non-text fields are identifiers), code (whole-file string and comment spans per language, Rust raw strings) and plain text.
  - Former names, pinned paths, unrelated files and the ledger comparison.
- **`sy names <repo> [--vault <dir>] [--json] [--write] [--rename <new>]`** reproduces the script's check, `--write` and `--rename`. CI runs it beside the Python script.
- **[`scripts/names-parity.py`](../../scripts/names-parity.py) compares the two:**
  - With the vault: 62 of 62 files identical in classes, counts, slot drift and identifiers.
  - Repo only: 49 of 49 identical.
  - The ledger each writes is byte-identical.
  - The check output and the rename review are identical text.
  - Breaking the `## History` rule on purpose fails the test, on the project's baton.
- **The general facts engine (`sy-check/facts`, `sy_model::markers`):**
  - **Markers:** the model §7.1 grammar for `sy:view`, `sy:fact`, `sy:sealed` and `sy:pinned`. Markers in fenced or inline code are examples, not markers. Nesting, unclosed or unknown markers, bad ids and unknown keys are `facts.markers` errors. Markers in a skill body are a hint, because skills are exported.
  - **Fact homes:** `<node-id>.<field>` resolves to a JSON node's field, a frontmatter field, or a labeled bullet in the Live handoff section. That's the node's own, or the baton beside it, so a project README's ID reaches its `SESSION-STATE.md` (D57). Only typed files are nodes, so a schema example that copies an ID isn't a home.
  - **Checks:** `facts.drift` (a slot that differs from its home, or names a fact that doesn't exist) and `facts.view-current` (a view that differs from what `views.json` renders). Pinned regions are skipped.
  - **Views:** definitions from `views.json`. They select by node type and `where`, sort, and fill `{field}` and `{baton.field}` templates.
  - **`sy facts <workspace> --layout <file> get|impact <node-id>.<field> [--json]`.** On the Synapse repo, the brand name resolves from `brand/brand.json`, and the impact review finds the README's slot and 28 files that mention it.
  - **The live workspace** has no markers or views yet; the migration (model §13) adds them.
- **Not yet:** applying updates (`--apply-slots`, regenerating views, mention edits) waits for the writer, item 8.

### 8. Writer and proposals (`sy-write`)

- **The only path that changes files.** Every change is a proposal with a diff, applied or rejected as a whole.
- **Byte safety:** the editor rules (line endings, BOM, no normalizing) and the watcher rules (atomic write, compare and swap, quiet period, skip unchanged).
- **Generated text is Linter-clean:** a fixed point of the workspace's enabled Linter rules, which are read from its settings.
- **Frontmatter edits change only the lines they must (D79, proposed):** the keys that change, rewritten in D74 form, with every other byte left alone. That's exactly how the 14 fix-backs were applied safely. A full YAML round-trip library would reformat whole blocks.
- **Gate:** E6.

**Done (2026-10-15):**

- **`sy-write`, the only path that changes files:**
  - **`encoding`:** strict UTF-8. Invalid files are read-only, never repaired. The BOM is kept, the file's own line ending is used for added lines (CRLF wins a tie), and nothing is normalized.
  - **`frontmatter` (D79):** set or remove a top-level key. Only that key's lines are rewritten, in D74 form: quoted when a YAML 1.1 reader would retype it, wikilinks quoted, bare dates plain, block lists. Comments, order and every other byte stay.
  - **`edits`:** exact byte-range replacement, which never splits a character. Slot and view updates (model §7) are built on it, and pinned regions are skipped.
  - **`proposal`:** changes with a unified diff, applied as a whole.
    - Every file is compare-and-swapped first, so a file edited since stops everything.
    - A 3-second quiet period after outside changes.
    - Atomic writes: a dot-prefixed temp file, then a rename.
    - Unchanged files are skipped, and earlier writes are put back if a later one fails.
    - Undo uses the same compare-and-swap.
  - **`linter`:** reads the workspace's Obsidian Linter settings and applies its enabled rules: trailing spaces, consecutive blank lines, and the space after list markers. Generated view text must be a fixed point. Other enabled rules are listed as not checked.
- **E6 met** (`crates/sy-write/tests/e6.rs`). Every text file gets a real edit: a frontmatter key, or a one-character insert where there's no frontmatter. The result must equal the original plus exactly that edit, and taking it out must give the original byte for byte.
  - **The edge-case corpus,** in CI: 14 text files, including CRLF, CR-only, mixed endings, BOM, NFD, emoji, NUL, a 100 KB line and U+2028. The invalid-UTF-8 file is refused. Each also goes through a real apply and undo on disk. Nothing changed outside an edit.
  - **T1:** 2,112 text files, with 1,032 frontmatter edits and 1,080 text edits, and 24 binary files refused. Nothing changed outside an edit.
  - Dropping the BOM on purpose fails the test on both BOM fixtures.
- **`sy names --apply-slots`** now runs through the writer. It prints the proposal's diff, then applies it with compare-and-swap. In a scratch repo it fixed a drifted slot, kept CRLF, and left a slot shown in inline code alone.

### 9. The `sy` CLI

The commands, each with `--json` for agents:

- `sy index`
- `sy check [--fix]`
- `sy route "<request>"`, whose output matches `skill-loadset.py`'s format
- `sy tool run <id> [run]`
- `sy facts impact <fact> <new value>`
- `sy propose …` and `sy apply <proposal>`

**Done (2026-10-15):**

- **`sy route` matches `skill-loadset.py`** in both formats: the text report and `--json`, byte for byte, including its exit code 2 when nothing loads. 8 requests were compared, among them quotes, backslashes, accents, an emoji, a tab and a newline. `--hints` adds the Layer 0 lines.
- **`sy check --fix`** applies the checks' mechanical fixes as one proposal that changes each file once. It prints the diff, saves the proposal, applies it, then checks again.
  - **What it fixes:** a drifted slot takes its home's value, a stale view is regenerated, and a frontmatter value a YAML 1.1 reader would retype is quoted (D74).
  - **What it leaves, with why:** migration groups (D88), tabs, duplicate keys, lists of wikilinks, and views whose rendered text isn't Linter-clean.
  - **On a copy of T1:** 10 of 10 `frontmatter.portable` issues fixed in 10 files. Every change only adds quotes around the same text, and nothing else in any file moved. On the live workspace there is nothing to fix: the fix-backs already landed.
- **`sy facts impact <fact> <new value>`** prints the impact review, plus a saved proposal that changes the home, every slot and every view. Plain-text mentions are listed for review, never edited.
  - **Homes:** a JSON field changes in place (only the value's bytes), a frontmatter field changes by D79, and a baton bullet changes on its line.
  - **Views follow:** a view that shows, selects by or sorts by the field is re-rendered with the new value. A paused project leaves an "active projects" view.
- **Saved proposals:** `sy propose <workspace> fix | set <fact> <value> | frontmatter <file> <key> <value>`, then `sy apply <workspace> <id>`, `sy undo <workspace> [<id>]` and `sy proposals <workspace>`.
  - They live in the app's data folder beside the index, readable by the user only, never in the workspace.
  - A saved proposal is checked against its hashes before it's applied. A file edited since the proposal was made stops it, and nothing is written.
- **The writer refuses paths outside the workspace:** absolute paths, `..` and symlinks (an early piece of item 11).
- **Every command takes `--json`.**
- **Tests:** an end-to-end CLI test runs check, fix, undo (byte for byte, CRLF kept), a fact update applied later, an apply stopped by a hand edit, and an escape attempt.

### 10. Corpus, parity harness and scorecards

- **Refresh the pinned snapshot** to the workspace commit that includes the fix-backs: T1b.
- **The parity harness:**
  1. Run today's validators on the snapshot.
  2. Normalize their issues to finding form.
  3. Diff them against `sy check`.
- **Scorecards** report E1–E8 on every run. The committed synthetic corpus grows from the spikes' edge cases.

**Done (2026-10-15):**

- **T1b, the new pinned snapshot:** workspace commit `0f46578`, after the fix-backs. 2,158 files, 1,291 of them Markdown, read-only and local only, like T1. Its routing oracle was rebuilt from today's routers: 5,488 requests, and the workspace's own 119 routing cases all pass. T1 stays for the defects it still holds. See [corpus/README.md](../../corpus/README.md).
- **The E1 parity harness,** [`scripts/e1-parity.py`](../../scripts/e1-parity.py), runs today's validators and `sy check` on a writable copy, normalizes both to (check, file, detail) and compares them:
  - **frontmatter:** `standards-lint.py`'s portability rules against `frontmatter.portable`, as found, then again after planting one of each defect.
  - **integrity:** `validate-integrity.py` and `validate-links.py` against the ported rules, as found, then with planted defects (`integrity-parity.py`).
  - **tools:** each checking tool's read-only `check` run, run directly, against `sy check --tools`.
  - **skills-ref,** the official skills validator, reinstalled with Sean's OK (2026-10-16). It's compared file by file with `sy`'s skill rules, in three stages:
    - as found;
    - converted to the D51 layout, because the validator stops at the first fatal problem (the Stage 0 method);
    - with one of each name, description and compatibility defect planted.
    - Before migration `sy` groups the skill rules (D88), so a `workspace.json` with a model version turns on per-file reporting for the comparison.
  - A finding only the validators make fails E1 unless a documented difference explains it: a file inside a nested repository (D86), a file tracked despite a `.gitignore` rule, or `aliases` at a skill's top level (D52).
  - **T1b:** 510 of 510 found, none explained away. **T1:** 529 of 529, including its 10 real portability defects.
  - **The validator on 348 skills:** 344 fail as found. 52 fail in the D51 layout, all on description length (D53), the same 52 `sy` reports. Every rule kind matches when planted.
- **The scorecard,** [`scripts/scorecard.py`](../../scripts/scorecard.py), runs E1–E8 on a snapshot and saves JSON and a readable page in the sandbox. `--publish` writes the counts-only page here: [scorecard.md](scorecard.md).
  - **E4 measures the watcher's path:** `sy index --changed <path>` updates just that file, as the app's file watcher will. It takes about 1 ms. A full re-walk that finds the change takes about 90 ms, and the scorecard reports both.
- **T3 in CI,** [`corpus/t3/seeded/`](../../corpus/t3/seeded/): a synthetic workspace with one of each defect `sy check` finds, and an answer key. [`scripts/t3-check.py`](../../scripts/t3-check.py) requires 100% recall and 100% precision. It also runs `--fix` on a copy, checks which fixes were made and which were left, and checks that `sy undo` puts every byte back. 19 of 19 found, 0 extra.
- **Fixed along the way:** a migration group of one now reads "1 script has", not "1 scripts have".

### 11. Security review (stage start)

Stage 1 threats to cover:

- **Path escapes** in the writer: `..`, absolute paths, symlinks. The workspace MCP server's guards are the starting point.
- **Resource attacks:** YAML alias bombs, huge files and pathological regexes in triggers.
- **The tool runner's trust boundary** (item 6).
- **Index privacy:** the index caches workspace text, so it lives in the app's data folder with user-only permissions.

**Done (2026-10-15):** [security-review.md](security-review.md). All four threats are covered and tested.

- **Path escapes:** the writer refuses absolute paths, `..` and symlinks, for reads and writes, and saved proposals are hash-checked.
- **Resource attacks:** a YAML alias bomb was already stopped by the reader's budget, and triggers are matched as words, not patterns. **Fixed:** a huge file was read whole. Files over 16 MB are now indexed by path and hash only, with a `coverage.too-large` issue. A 200 MB file went from 4 s and a 97 MB index to 0.12 s and 64 KB.
- **The tool runner:** your own workspaces only (D80), `--allow-write` for writing runs, no shell, input closed, timeouts.
- **Index privacy, fixed:** the index and its folder were readable by other users. They're now the user's only (0600 and 0700), like saved proposals.
- **Left for Stage 2:** stop a timed-out tool's whole process tree, give scheduled tools a minimal environment, and exclude the index from backups.

## Decisions (approved by Sean 2026-10-15)

| # | Proposal | Why |
|---|---|---|
| D79 | The writer edits frontmatter line by line: only changed keys are rewritten (in D74 form), and every other byte is kept, including comments and key order. A full YAML round-trip library isn't used for writes. Reads still use `serde-saphyr`. | Lossless by construction. The 14 fix-backs were applied this way with zero collateral changes. YAML editing libraries in Rust are pre-1.0. |
| D80 | The tool runner lives in the core library (`sy-check`) in Stage 1, and the tray service schedules it in Stage 2. Tools from imported or third-party workspaces never run before review. | The CLI and CI need the runner before the app exists. Running unreviewed scripts would be code execution from data. |

## What you'll be asked for

- ~~Approve D79 and D80.~~ Approved 2026-10-15.
- ~~OK to reinstall `skills-ref` for E1.~~ Approved 2026-10-16; E1 covers it.
- **At the end of the stage:** look at the [scorecard](scorecard.md), and try `sy check` and `sy route` on the live workspace.
