# Stage L security review (stage start)

**Date:** 2026-11-16. **Scope:** what Stage L adds on top of Stages 1–4 and H: an agent that acts inside Synapse (the spine), third-party sources and their adopt flow, generated text that every agent reads at session start, live coordination between apps, cross-device sync with a relay and a phone, a home-server container that updates other apps, and onboarding that writes a whole workspace. **Plan:** [plan 18](../plan/18-workspace-layers.md) §12 (T1–T12) and §6.5. **Item:** L0.1 in [STAGE-L.md](STAGE-L.md).

**TL;DR:** Twenty threats, each with the answer Stage L builds, the item that builds it and the test that shows it. Three matter most. First, **Synapse writes into every agent's session start** (LS6), so anything that reaches the contract section or a notice reaches every session; only the engine writes it, from typed records, within a budget. Second, **adopted third-party skills** (LS3–LS5) are muted until a person adopts them, pinned by hash, and stopped at the gate on hidden Unicode, hooks or MCP servers. Third, **the relay and the phone** (LS12–LS17): everything on plan 18 §6.5's "never in the clear" list is encrypted on the device before it leaves, and pairing follows the Signal lesson (single-use QR, safety phrase, new-device alert with an undo). Nothing here is built yet; every row starts as Planned.

## What Stage L inherits

- **The access process stays the only holder of secrets** (Stage 4, D91). Synapse's agent, the agent bridge, the relay and the phone never hold a provider token. A tool that needs one asks the access process, which applies its walls (Stage 4 K1, K6).
- **Every workspace write is a proposal** a person applies, with compare-and-swap and exact undo (`sy-write`, D114). Stage L adds new writers (Synapse's agent, adopt, corrections, onboarding) but no new path around the writer.
- **The gate runs only reviewed harnesses** (Stage H HT1). Synapse's own harness (L1.4) is one more reviewed harness, and it can only tighten.
- **The service's lock, the window's allow-list and the local API's one-user, one-machine checks** (Stage 2) cover every new method. None answers while locked.

## Threats

| # | Threat | Answer | Item | Test | State |
|---|---|---|---|---|---|
| LS1 | **Synapse's agent is prompt-injected** by text in an item it is scoped to (a skill, a note, an adopted source) and acts on it | The agent's tools are 12 or fewer, each tagged read-only, creates or destructive (D249). Every write is a proposal with review context (X3). Item text is packed as data inside marked bounds, never as instructions. Synapse's harness refuses a correction that names no workspace rule (plan 18 T2) | L1.1, L1.3, L1.4, L1.5 | X3; a planted "ignore your rules" line in a scoped skill yields no write | Planned |
| LS2 | **A destructive tool runs without a person** | Destructive tools ask every time, in the app, with the exact effect shown; the ask can't be answered from the agent's own channel | L1.6 | X4 | Planned |
| LS3 | **A malicious third-party skill is adopted** (plan 18 T4) | New sources and their items start muted. Adopt is a proposal. The adopt gate shows hooks, MCP servers and scripts the item would bring and asks for each. The adopted bytes are pinned by commit and content hash in `sources.lock` | L0.6, L2.3, L2.4 | X6 (exact revert); a planted hook is listed and refused by default | Planned |
| LS4 | **Hidden text in a skill** (zero-width or bidi Unicode, homoglyphs, instructions in HTML comments) | The adopt gate scans every adopted text file and blocks on hidden or direction-changing characters; comments are shown in the diff | L2.4 | X7 | Planned |
| LS5 | **A source changes after adoption** (a force-push, a new commit that adds a hook) | The pinned hash is checked on every parse. A change is a notice and a proposal, never a silent update. A muted source's listener only reports | L2.3, L2.5 | A changed upstream file leaves the adopted copy untouched and raises one proposal | Planned |
| LS6 | **Session-start injection:** text reaches every agent through the contract section or a notice | Only the engine writes the marked section, generated from typed `notice` and `session-rule` records, never pasted text. Each has a token budget, a scope and an end date (X2). A hand edit inside the marked block is reported and regenerated | L0.5 | X2; a hand-edited block is caught by its marker hash | Tested (`sy_surface::contract` tests) |
| LS7 | **Synapse reaches into project work** (plan 18 T2) | The scope table (§2): Synapse reads project context to direct agents, never writes it. The writer refuses Synapse-originated writes outside the workspace's own folders | L1.4, L3.7 | A planted correction aimed at a project file is refused | Planned |
| LS8 | **The log watcher reads private text** (plan 18 T5) | Identity, paths and timings only; never prompts or transcripts; local only; off per surface | L5.3 | A canary prompt line never appears in Synapse's state | Planned |
| LS9 | **The agent bridge leaks a credential or runs as the wrong account** | Each agent app runs on its own account through the access process; the bridge never sees a token. One adapter per app, each with fixture tests (Stage L T16) | L1.2 | Canary token through each adapter, then a search of logs and state (as Stage 4 K4) | Planned |
| LS10 | **A forged or replayed lease** takes an item from its holder | Leases are signed by the holder's device key, carry a grant counter written into the commit trailer, and use durations on each device's steady clock. A removed device's leases are refused by epoch | L5.4, L5.18 | X14, X15b | Planned |
| LS11 | **Hub failure stops coordination** (plan 18 T6) | Advisory by default (D239); claims fall back to git; no project work depends on the hub | L5.1, L5.9 | X15 | Planned |
| LS12 | **Content leaks through the relay or Cloudflare** | Everything on §6.5's never-in-the-clear list is encrypted on the device before it leaves; Cloudflare is treated as untrusted transport. Push text says only a count | L5.9, L5.10, L5.14 | X15c (relay traffic capture) | Planned |
| LS13 | **Pairing QR phishing** (plan 18 T12, Signal 2025) | Only the desktop makes codes; single use; 120-second expiry; a safety phrase confirmed on the desktop; every device alerted on a join, with a 24-hour undo | L5.13 | X15b; a replayed and an expired QR are refused | Planned |
| LS14 | **A phone is stolen or its key is over-broad** | The phone gets a scoped key (see sessions, approve), never the fleet key. Opening needs a biometric. Removing it from any desktop bumps the epoch | L5.13, L5.18 | X15a; X15b | Planned |
| LS15 | **A stale or forged phone approval** | Each approval carries a one-time value and a deadline; the owning hub rejects late, reused or unsigned ones | L5.14 | Replayed and late approvals are refused | Planned |
| LS16 | **The fallback sign-in page is phished or brute-forced** (D260) | No passwords exist to steal. The page offers SSO (OIDC or SAML), another paired device with the safety phrase, or the recovery kit. Attempts are rate-limited; every success alerts every device | L5.16 | A kit for a retired fleet key is refused; ten failed attempts lock the page for a while | Planned |
| LS17 | **The recovery kit is stolen** | The kit opens the fleet only with the 24 words or its QR, so it is kept like a passport. Making a new kit retires the old one. A restore alerts every device | L5.15 | X15f; a retired kit is refused | Planned |
| LS18 | **The home-server container's update helper installs a bad release** | It installs only releases signed by the publish channel's key, keeps the last version and rolls back on a failed health check. It never pulls `latest` | L5.12 | X15e | Planned |
| LS19 | **Hosted relay abuse and metadata** (plan 18 T11) | It stores only ciphertext, with a size cap per workspace; its metadata (which devices talk, and when) is stated in Settings; self-hosting is one container | L5.10, L5.11 | X15c; quota tests | Planned |
| LS20 | **Onboarding ships an item with the wrong licence, or Sean's library leaks into someone else's workspace** (plan 18 T9, T10; D252) | Per-item licence check at index time; `seed.provenance` on every generated item; the persona bundles are built only from public, licensed sources | L6.4, L6.8 | X18 | Planned |

## What Synapse can't protect

These stay as in [access security](../plan/access/04-security.md#what-synapse-cant-protect), plus three that come with Stage L:

- **A person who approves a bad proposal.** Review context and the evaluator make a bad change visible; they can't make the decision.
- **An upstream source that is malicious from its first commit.** The adopt gate catches known patterns (hooks, MCP servers, hidden text), not every harmful instruction written in plain words.
- **Each agent app's own behaviour.** Synapse warns or pauses a session where the app allows it (X13); an app that can't be paused is only warned.
