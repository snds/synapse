# Workspace model

The exact definition of a workspace: node types, files, fields, edges, values, facts and checks.

| File | What |
|---|---|
| [model-v1.md](model-v1.md) | The contract (v1, approved 2026-10-14). |
| [`../../schemas/v1/`](../../schemas/v1/) | JSON Schemas (draft 2020-12), one per type, with ids `urn:sy:schema:v1:<name>`. Examples are in `examples/`. |
| [dialects/snds-workspace.layout.json](dialects/snds-workspace.layout.json) | The layout map for Sean's numbered-folder workspace. It reaches 100% coverage on the T1 snapshot. |
| [sources-lock.md](sources-lock.md) | `sources.lock`: the workspace's sources and adopted items, how they are read, written and pinned, and the migration from Claude Code's plugin settings. |
| [switches.md](switches.md) | Switches and the order of preference: which items are on, from which source, in which order; one key per item (Stage L L2.2). |
| [listener.md](listener.md) | Mute and the listener: muting as a proposal, the schedule, what counts as a change, the inbox, the one proposal for an adopted item, and the cache's lock (Stage L L2.3). |
| [connectors.md](connectors.md) | Connectors: how each kind of source is listed and fetched, one adapter per format, and what they never do (Stage L L2.1). |
| [app-setup.md](app-setup.md) | Wiring agent apps: `sy setup <app>` writes each app's hooks, `sy prime` registers a session and shows its notices, and the hub keeps who has seen each one (Stage L L5.2). |
| [starter-catalog.md](starter-catalog.md) | The starter-persona catalog: the nine personas as data, licence rules, index time, pins and bundles (Stage L L6.4). |
| [detect-and-wire.md](detect-and-wire.md) | Detecting the agent apps on a computer and wiring them all in one plan a person applies once: `sy setup detected` (Stage L L6.1). |
| [overlap.md](overlap.md) | Overlap: items in different sources that do the same job, rules that contradict, how clusters are ranked and what each recommends; exit test X5 (Stage L L2.7). |
| [combine.md](combine.md) | Combine through chat: an overlap drafted into one item by an agent, each quote checked, then one proposal that adds the item, switches the others off and records `combined_from` (Stage L L2.8). |
| [adopt.md](adopt.md) | The adopt gate: preview, the hidden-text and skill scans, a yes for each hook, MCP server and script, the licence and its notice, placement by the routing map, the pin, and exact revert (Stage L L2.4; LS3, LS4; X6, X7). |
| [integration-ratings.md](integration-ratings.md) | How each part of a repository is rated before it is added |
| [provenance.md](provenance.md) | Where an adopted or combined item came from (the lock entry, its ledger row, the pin check), the stamp, and reverting one adoption exactly, folders too (Stage L L2.6; X6). |
| [drift.md](drift.md) | The drift audit: each adopted item against its pin, local and upstream drift told apart, keeping or putting back a hand edit, licences lost upstream, Create's ID line, and folders pinned by their hash (Stage L L2.5; LS5). |
| [holding-area.md](holding-area.md) | Import through the holding area: a read-only snapshot, every item live, dead or unsure from evidence, live items promoted in batches through the adopt gate, dead ones archived with provenance, and the layout map (Stage L L6.9; X17). |
| [cleanup.md](cleanup.md) | The clean-up scan: duplicates, stale items, orphans, misplaced files, oversized batons and broken links, each with its rule and a proposal; what is safe archived in one step, what could damage the workspace held back (Stage L L6.10; SY-53). |
| [validity.md](validity.md) | Validity dates and "contradicts" links: when an item holds, the `validity.*` checks, and linking conflicting rules from overlap (Stage L L7.4). |
| [seed-provenance.md](seed-provenance.md) | The `seed.provenance` check: the seed record Create writes in `workspace.json`, the two allowed origins, catalog copies pinned in `sources.lock`, and exit test X18 (Stage L L6.8). |
| [starter-defaults.md](starter-defaults.md) | The starter defaults: the files written fresh for the gaps no licensed source covers, how Create places them, and the origin stamp `seed.provenance` reads (Stage L L6.5). |
| [starter-pick.md](starter-pick.md) | Skip to a starter persona or a blank workspace: the one function from a pick to Create's spec, where each kind of item goes, and the blank skeleton (Stage L L6.6). |
| [interview.md](interview.md) | The interview: the script as data, the next step and the tailored setup with no model, the agent saying each step, and the X16 estimate (Stage L L6.2). |
| [research.md](research.md) | Research my public work: only the links the person gives, read-only within a budget and robots.txt, findings in Synapse's words with their sources, fenced from the agent, kept or rejected before they shape the setup (Stage L L6.3; D265). |
| [preview-write.md](preview-write.md) | Preview and write: each catalog item read at its pin, every file grouped with its origin and licence, items dropped before writing, the one-step write, and what to connect when L6.8 lands (Stage L L6.7). |
| [skill-notes.md](skill-notes.md) | How a skill copied from a library fits the person: a note of theirs beside it, how it is drafted, where agents read it, and why the skill itself never changes (D291). |
| [filing-rules.md](filing-rules.md) | The filing rules: where agents file work and keep context and memories. The pinned copy, what a workspace gets, when nothing is added, and taking it out (D297). |
| [dialects.md](dialects.md) | The dialect layer: how the engine recognises a workspace's shape and types its files. The four built-in dialects are `dialects/*.dialect.json`. |
| [session-start.md](session-start.md) | The contract section in `AGENTS.md` and the session-start notice block: generated from `session-rule` and `notice` records, within 300 tokens (Stage L L0.5). |
| [project-tools.md](project-tools.md) | Which chats start with the servers Synapse places in agent apps: the workspace's lists, and the two tools that open one mid-chat (D295). |
| [hub.md](hub.md) | The hub (`sy-hub`, Stage L L5.1): the registry's live state in SQLite, the git ledger of what happened, and how `sy-session` became `sy-hub`. |
| [session-rules.md](session-rules.md) | Session rules over their life: where the records live, the ledger row each is judged by, and how review retires or renews them (Stage L L3.8). |
| [logwatch.md](logwatch.md) | Log watching (`sy_hub::logwatch`, Stage L L5.3): how the hub sees sessions from apps' session logs, keeping only who, where and when. |
| [leases.md](leases.md) | Leases (`sy_hub::lease`, Stage L L5.4): durations on each device's steady clock, safety margins, the grant counter in the commit trailer, contested leases, and the checks on a lease from another machine (LS10). |
| [events.md](events.md) | The event stream (`sy_hub::stream`, Stage L L5.8): each hub's events numbered in order, the local subscription, typed gates, the persona walls before anything leaves, and signed batches. |
| [handoffs.md](handoffs.md) | Handoffs and the family tree (`sy_hub::handoff`, `sy_hub::family`, Stage L L5.7): the baton through the writer, the ready prompt, the notice, leases passed with no gap, and which session started which. |
| [watcher.md](watcher.md) | The watcher and live parser (`sy_service::parser`, Stage L L3.1): what each kind of change costs, bursts and git checkouts, and how a move is seen as a move (X8). |
| [one-index.md](one-index.md) | One index over every source (`sy_index::items`, Stage L L3.2): each item's source, switch state and rank, stored beside the files, kept current by the watcher and by listings; when the parser follows a new dialect. |
| [approved-sources.md](approved-sources.md) | `approved-sources.json`: the repositories the person approved, each at one version, and the nightly scan that prepares them. |
| [sources-place.md](sources-place.md) | The Sources place (Stage L L2.9, SY-20 to SY-26): the screens, the `sources_*` methods, and that every change to `sources.lock` is a proposal. |
| [claims.md](claims.md) | Claims on context items (`sy_index::claim`, Stage L L5.5): naming an item by key, file or name, and a lease on an item covering its folder and every file in it. |
| [harness-catalog.md](harness-catalog.md) | The harness catalog (`sy_harness::catalog`, Stage L L4.1, SY-40): every harness from the library, the workspace and every source, with what it controls, gates and relies on, its last run, and where it can block. |
| [last-run.md](last-run.md) | The last-run view (`sy_service::last_run`, Stage L L4.4, SY-42): a harness's runs from the hooks' gate events, laid onto the diagram, with replay (X12). |
| [harness-graph.md](harness-graph.md) | A harness's diagram, design view (`sy_harness::graph`, Stage L L4.2, SY-41): nodes, typed ports and edges, and a layout built from the files, never by hand (X11). |
| [node-panel.md](node-panel.md) | The harness diagram's side column (Stage L L4.7 and L4.5, SY-41 and SY-43): the chosen node's panel with "Ask about this", and a blocked gate's detail with Fix or Override. |
| [scoring.md](scoring.md) | Scoring and pausing (`sy_hub::contend`, Stage L L5.6): who yields when two sessions want one file, enforced or advised per app, `sy sessions lease`, and the git commit guard (X13). |
| [pairing.md](pairing.md) | Pairing (`sy_hub::pair`, `sy_hub::roster`, `pwa/`, Stage L L5.13): QR or typed code, the safety phrase, scoped keys, every desktop told with a 24-hour undo; the device key that replaced the interim key (X15b). |
| [device-removal.md](device-removal.md) | Device removal (`sy_hub::removal`, Stage L L5.18, SY-70): revoke here and everywhere by a signed note, at the relay, re-vouch under the fleet key; undone only by pairing again with a new key (LS10, LS14, X15b). |
| [recovery-kit.md](recovery-kit.md) | The recovery kit (`sy_hub::kit`, `sy_relay::recover`, `pwa/src/restore/`, Stage L L5.15): 24 words and a QR, the fleet key it seeds, a new kit retiring the old, a restore from the kit alone with every device told (LS17, X15f). |
| [password-managers.md](password-managers.md) | Password-manager hand-offs (`app/src-tauri/src/pwmanagers/`, Stage L L5.17): the recovery kit saved through `op` or `bw` by its input pipe only, and the Lockdown local-channel client with what Lockdown must expose. |
| [sign-in.md](sign-in.md) | The fallback sign-in page (`pwa/src/pages/SignIn.tsx`, `sy_relay::signin`, `sy_hub::pair::Request`, Stage L L5.16): single sign-on through OIDC with PKCE, a QR a paired desktop answers, the kit check, ten failures lock it (D260, LS16). |
| [transport.md](transport.md) | The transport (`sy_hub::transport`, Stage L L5.9): the network or Tailscale, then iroh, then the relay, then git; every frame sealed end to end; the persona walls; the read view per device; claims surviving through git (X15). |
| [phone.md](phone.md) | The phone web app (`sy_hub::phone`, `pwa/`, Stage L L5.14): its sealed view by the relay only, asks with a one-time value and a deadline, signed decisions the owning hub checks (LS15), count-only alerts. |
| [server-updates.md](server-updates.md) | The update helper for server apps (`relay/src/updates/`, Stage L L5.12): signed releases from the shared channel, digest-pinned images, update and roll back through the Docker API, opt-in (LS18, X15e). |
| [relay.md](relay.md) | The relay (`sy-relay` in `relay/`, Stage L L5.10): sealed store-and-forward, sign-in by device key over a fresh challenge, only ciphertext, caps and rates, Web Push carrying only a count, sealed git bundles, and the X15c traffic capture (LS12, LS19). |
| [summaries.md](summaries.md) | Summaries (`sy_direct::summaries`, Stage L L3.3): an L0 line and an L1 overview per item and folder in one `_summaries.json` per folder, each with its source's hash; drafted from what files say, or by your agent on request; regenerated only when a hash moves; `sy summaries check`. |
| [directions.md](directions.md) | Directions (`sy_direct::directions`, Stage L L3.4): an item's ordered read path, each step with its hash and depth (L0, L1 or full), what loads before it read at L1 when a fresh summary is cheaper than its file; one small route file per item (`_directions/<item>.json`), written by proposal; the `directions.stale` check (X8); `sy directions`. |
| [routing-directions.md](routing-directions.md) | The routing suite on directions (`sy_direct::suite`, Stage L L3.5): X9 in both dialects (every routed item's path, each own trigger's path), the route files' X8 check, and the X10 token test against today's route files, with and without summaries; results on T2, a layered fixture and Sean's workspace. |
| [`../../scripts/check-schemas.py`](../../scripts/check-schemas.py) | Proves the schemas are valid, and that each example passes or fails as intended |
| [`../../scripts/model-fit.py`](../../scripts/model-fit.py) | Measures coverage and fit for any workspace and layout map |

**Status:** v1, approved by Sean on 2026-10-14. Decisions D54–D62 are listed at the end of the model and in the [decision log](../plan/decisions.md).

**How it relates to the plan:** [plan/01-workspace-model.md](../plan/01-workspace-model.md) explains the ideas. `model-v1.md` is the precise version that the engine, importer and generator are built against.
