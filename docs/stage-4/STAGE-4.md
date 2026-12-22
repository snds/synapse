# Stage 4: Personas and access

**Goal:** the right login and the right tools for each persona, everywhere. The goal comes from the [roadmap](../plan/07-roadmap.md#stage-4-personas-and-access); the design is the access module ([overview](../plan/access/00-overview.md), [systems](../plan/access/01-systems.md), [how it works](../plan/access/03-how-it-works.md), [security](../plan/access/04-security.md), [phases](../plan/access/06-phases.md)). Size: 10–15 focused weeks in the roadmap, which counted the access phases alone. With personas, sealed facts and the Integrations screen this plan sizes it at about 19.

**Status:** **started 2026-11-02, on Sean's go ("Stage 4: go").** Drafted 2026-10-19. **Item 1 done (2026-11-02):** this plan brought up to date, and the [stage's security review](security-review.md) (K1–K15). Built ahead of the access process: the connections slice (D146) and workspace setup (D147), both read-only or approval-gated (item 10 below). Stage 3's open parts (agent runs, the skill library, Windows) run alongside; nothing here waits on them. D109–D113 approved by Sean 2026-11-04. **New since the draft:** an Apple Development certificate on the free Personal Team (team `2B9BGCJ7YZ`, read from SP2's signature 2026-11-04; the certificate's name shows a different, personal ID), so SP2 and SP3 can start on the Mac (K2, K3); Developer ID and notarization still wait for the paid membership (D94).

**TL;DR:**

- **One new program, `sy-access`,** the only part that ever holds a secret. It runs beside the tray service from login, decides every request from your rules, and fails closed (D91).
- **Three phases, each useful on its own:** **Watch** sees credential trouble before a tool fails (no secrets held); **Broker** gives git, `gh`, SSH and other tools the right identity with no "active account" to flip; **Gateway** lets agents use Linear, Jira and GitHub through the right account without ever seeing a token.
- **Personas in the model,** including two installs of the same app, each tied to one persona; each install gets only its persona's rules, skills and tools.
- **Sealed facts (D64):** sensitive specifics become slots with generic stand-ins in the files, their values in an encrypted store per persona, with a guard that refuses writing a value into a plain file.
- **The Integrations screen:** every MCP server, CLI and API connection per persona, with the externals lifecycle (D108).
- **Done when:** two weeks of daily use on all three devices with no wrong-identity event and no manual `gh auth switch`, the red-team scenarios pass, and two Claude desktop installs, one per persona, are each routed correctly.

## What earlier stages already give

| Piece | Where | Used by |
|---|---|---|
| The tray service, resident from login, its scheduler and notifications | `sy-service` (Stage 2, D91) | 4, 5 |
| The local API: one user, one machine, socket or pipe (D96) | `sy-service`, `sy-os` | 4 |
| OS calls: Touch ID and Hello, the pipe's access list and client check (D92) | `sy-os` | 4, 6 |
| The device data key, unlocked by Touch ID or a Hello passkey (D93) | `sy-os`, `sy-service` | 6, 15 |
| `age` sealing, tested in the sealed-note spike (D73, D77) | Stage 0 spike, `sy-service` | 15 |
| Surface detection and the catalog: 39 apps, where each reads its rules | `sy-surface`, `catalog/surfaces.json` | 5, 13, 14 |
| The Surface installer: marked blocks, records, byte-exact uninstall | `sy-surface` (Stage 3 item 12) | 11, 13, 14 |
| The facts engine: homes, slots, views, drift | `sy-check/facts` | 15 |
| Health's one issue list, the tray's states, the Agent apps screen | `app/` | 5, 10, 13 |
| Project connections (GitHub, Jira, Linear) and tickets through your own `gh` | `sy-service` | 16 |
| The workspace's `externals.py` and its reviewed-plan contract (D108) | the workspace | 16 |
| The identity host for MCP logins, static files on Cloudflare Pages (D75, D76) | Sean's zone | 12 |

## Exit tests

The stage is done when these pass on the Personal MBP, the Windows PC and the Work MBP. Scenario IDs (S1–S12) are the access plan's [red-team scenarios](../plan/access/04-security.md#security-testing-plan).

| # | Test | Measure | Target |
|---|---|---|---|
| A1 | **Watch** | Real credential incidents over two weeks on all three devices | Every one notified before a tool failed; fewer than one false alarm a day |
| A2 | **Right identity** | Wrong-identity commits, pushes or tracker writes over two weeks of daily use | 0; and 0 manual `gh auth switch` |
| A3 | **Helper speed** | The git credential step | Under 50 ms at the 95th percentile |
| A4 | **Walls hold** | Property tests over random rules and contexts | A wall is never crossed; an unmatched request is always refused |
| A5 | **Red team** | Scenarios S1–S4 and S8–S12, scripted | All pass (S5–S7 are the fleet's, Stage 6) |
| A6 | **No secret at rest** | A canary token through every flow, then a search of logs, state, crash output and process environments | Found nowhere |
| A7 | **Gateway** | Two Linear workspaces, Jira and GitHub's MCP server, from Claude Code and Cursor, on Mac and Windows | All work; employer identities exist on the Work MBP only |
| A8 | **Two installs, two personas** | Two Claude desktop apps, one per persona | Each gets only its persona's rules, tools and accounts |
| A9 | **Drift** | A surface's MCP config edited by hand, or by the app itself | Caught within a day, with the fix offered |
| A10 | **Sealed facts** | A sealed value written into a plain file by the app, an agent or a merge | Refused; the canary value appears in no file in git |
| A11 | **Clean uninstall** | git config, PATH and each app's config before install and after `sy uninstall` | Identical, byte for byte |
| A13 | **Mixed sessions hold the walls** | A cloud session with one personal and one employer repo: commits, pushes, merges and workspace writes from each | Each repo gets its own persona's identity and conduct; no employer content in a personal file; no merge or default-branch push in the employer repo |
| A12 | **Windows matches the Mac** | A1–A11 on the Windows PC (personal identities only) | Same results |

## Work items

| # | Item | Where | Depends on | Size (days) |
|---|---|---|---|---|
| 1 | **Stage start:** this plan, the decisions, the threat-model review | docs | — | 2 |
| 2 | **Spikes** SP1–SP6 (the access plan's Phase 0) | `spikes/` | 1 | 5 |
| 3 | **Personas, instances and the policy:** the model, the rules file, the rule engine and tester | `sy-model`, `sy-access` (new) | 1, D109 | 8 |
| 4 | **The access process:** from login, socket or pipe, roles, caller check, fails closed | `sy-access`, `sy-os` | 3, D110 | 6 |
| 5 | **Watch:** the checks, in Health, the tray and notifications; `sy status`, `sy doctor` | `sy-access`, `app/` | 4 | 6 |
| 6 | **Secure storage:** class vault keys on each OS | `sy-access`, `sy-os` | 4, D93 | 6 |
| 7 | **Sign-in and tokens:** device flow, `gh` import, pasted token, SSH keys, pinning, refresh | `sy-access` | 6, D112 | 6 |
| 8 | **The doors:** credential helper, commit identity, `gh` shim, `sy ssh`, `sy run`, `sy as`, `sy explain` | `sy` | 7 | 7 |
| 9 | **The audit log** and Activity | `sy-access`, `app/` | 4 | 3 |
| 10 | **Personas & access screens:** Identities, Rules with the tester, Activity | `app/` | 5–9 | 6 |
| 11 | **Install and uninstall** for git config, PATH and app configs | `sy`, `sy-surface` | 8 | 3 |
| 12 | **The gateway:** `sy mcp` relay, MCP sign-in, upstream modes, tool policy | `sy-access`, `sy` | 7 | 9 |
| 13 | **Surfaces:** the gateway's entries placed by the Surface installer, drift, hosted surfaces | `sy-surface`, `app/` | 12 | 5 |
| 14 | **Persona-aware placement:** each install gets only its persona's rules, skills and tools | `sy-surface` | 3, 13 | 4 |
| 15 | **Sealed facts:** the persona store, sealed slots, the write guard | `sy-check`, `sy-write`, `sy-access` | 6, D111 | 7 |
| 16 | **The Integrations screen,** with externals (D108) | `app/`, `sy-service` | 12, D113 | 6 |
| 17 | **Windows parity** on the Windows PC | all | 2–16 | 4 |
| 18 | **Rollout:** Personal MBP, then the Windows PC, then the Work MBP; two weeks of daily use | — | 2–17 | 2 |
| 19 | **Stage 4 scorecard** | `scripts/` | all | 2 |
| | **Total** | | | **97 days, about 19 weeks** |

```mermaid
flowchart LR
  I1["1 Stage start"] --> I2["2 Spikes"] --> I3["3 Personas and policy"] --> I4["4 Access process"]
  I4 --> I5["5 Watch"]
  I4 --> I6["6 Secure storage"] --> I7["7 Sign-in"] --> I8["8 Doors"] --> I11["11 Install, uninstall"]
  I4 --> I9["9 Audit"]
  I7 --> I12["12 Gateway"] --> I13["13 Surfaces"] --> I14["14 Placement"]
  I6 --> I15["15 Sealed facts"]
  I12 --> I16["16 Integrations"]
  I5 --> I10["10 Screens"]
  I8 --> I10
  I14 --> I17["17 Windows parity"] --> I18["18 Rollout"] --> I19["19 Scorecard"]
```

_Arrows mean "needs". Watch (5) ships on its own once the process exists; Broker is 6–8 and 11; Gateway is 12–14._

### 1. Stage start

- This plan, with its exit tests and work items.
- **The threat-model review** the access plan asks for at the start of every phase: [security](../plan/access/04-security.md) brought up to date with what Stages 2 and 3 built (the service, the local API, the lock, the Surface installer), and a `security-review.md` for this stage in the shape of Stage 3's.
- The decisions below.

### 2. Spikes

The access plan's six questions, each answered with throwaway code before anything is built on it.

| Spike | Question | Where |
|---|---|---|
| SP1 | Does git pass the repo path to the helper (`useHttpPath`), and can the helper read the calling repo's remotes from its folder, in under 50 ms? | Mac now, then Windows |
| SP2 | Can the access process identify and verify its caller: macOS audit token to code signature, Windows pipe client to Authenticode? | **Mac: yes (2026-11-04)**, [result](../../spikes/sp2-caller-check/RESULT.md); Windows with SP6. D110 covers the meantime |
| SP3 | Keychain access groups for a signed CLI and process; Secure Enclave wrapping; on Windows a TPM-held key with Hello | **Mac, run 2026-11-04:** a bare CLI can't use access groups or keep a Secure Enclave key in the keychain (`-34018`); in-memory Secure Enclave wrapping works. **SP3b passed 2026-11-07:** inside an app bundle with the free team's profile, the data protection keychain stores and reads in the app's own group, another program can't see the item, and a Secure Enclave key is kept in the keychain. Windows later. [Result](../../spikes/sp3-keychain/RESULT.md) |
| SP4 | Can an `rmcp` stdio relay reach Linear's hosted MCP server with OAuth (dynamic registration) and with a bearer token, two Linear accounts side by side? | Mac now |
| SP5 | Do agent shells pick up the PATH shim and `GH_TOKEN` (Claude Code, Cursor, Codex), including non-interactive shells? | Mac now, then Windows |
| SP6 | Does Synapse coexist with Git Credential Manager on Windows, and which `ssh` does `core.sshCommand` reach? | The Windows PC |

**Done when** every spike is answered, or the design changed to match what was learned.

**SP1 on Linux (2026-11-02): answered yes** ([result](../../spikes/sp1-git-helper/RESULT.md)). git passes the path only with `useHttpPath` on, so item 11 sets it for routed hosts; it starts the helper in the repo's top folder (a worktree's remotes come through `commondir`), so the helper reads every remote without asking git; a clone has no repo yet and is classified by its URL. `git credential fill` p95 7.0 ms, the helper's own work p95 0.04 ms. **On the Personal MBP (2026-11-04): the same answers.** macOS's temporary folder is reached as `/private/var/…`, and the helper sees the resolved path; `git credential fill` p95 11.1 ms, the helper's own work p95 0.05 ms.

**SP4, local half (2026-11-02):** a byte-level stdio relay reaches a stand-in MCP server that needs a bearer token, two identities side by side from one binary, and no token ever reaches the app's side; a refused token comes back as "sign in again" ([result](../../spikes/sp4-mcp-relay/RESULT.md)). Linear's hosted server offers dynamic registration, public clients with PKCE and client metadata documents (read from its public metadata; nothing registered). The OAuth sign-in to two real Linear workspaces waits for Sean.

**SP5, ready to run (2026-11-04):** `spikes/sp5-shells/sp5.sh` marks each shell startup file with its own stand-in `gh` and marker, records what each agent app's shell sees, and puts every file back byte for byte ([how](../../spikes/sp5-shells/RESULT.md)). **On the Personal MBP (2026-11-04):** Codex's shell reads only `.zshenv`; Claude Code's login shell reads `.zshenv`, `.zprofile` and `.zshrc`, and macOS reorders PATH between them, so the last prepend wins. Item 11 therefore puts the shim's folder first in `.zshenv` and again at the end of `.zshrc`, without a duplicate. The Claude desktop app and Cursor's agent weren't probed; they can be added later.

**SP2 passed on the Personal MBP (2026-11-04):** [SP2](../../spikes/sp2-caller-check/RESULT.md) signs a stand-in server and caller with the Apple Development certificate, and the server checks each caller's code signature through the socket's audit token. It accepted only our helper. It refused our team with another identifier, an ad hoc signature and a script, and macOS killed the helper changed after signing before it could connect. The check takes 2.9 ms at the 95th percentile. So K2's signature check works on the free Personal Team; D110's interim rule stands until Sean's word, and Windows' half waits for SP6. **SP3 on the Personal MBP (2026-11-04):** [result](../../spikes/sp3-keychain/RESULT.md). The login keychain refused another program only because Sean clicked Deny, so it isn't K3's answer on its own. Access groups, and a Secure Enclave key kept in the keychain, both fail with `-34018`: they need an entitlement from a provisioning profile, which only an app bundle carries. A Secure Enclave key made in memory wraps and unwraps fine. So item 6 ships the access process as a signed bundle with a profile (SP3b tries that on the free team); until then, under D110, the fallback is the login keychain plus a Secure Enclave key saved in its sealed form. **SP3b, 2026-11-07, passed on the free team:** the bundle's profile grants the data protection keychain in the app's own group (another program can't see the item) and a Secure Enclave key kept in the keychain. Item 6 can start: the access process becomes a signed bundle; on the free team it runs on Sean's Macs, renewed by an Xcode rebuild, and other people's installs wait for D94. Sean chose the free membership for now (2026-11-07).

### 3. Personas, instances and the policy

- **Personas in the model:** users define their own; work and personal are defaults. Each app install is an **instance** tied to one persona, so two Claude desktop apps can belong to two personas ([workspace model](../plan/01-workspace-model.md)).
- **The rules file:** one TOML file, checked against `policy.schema.json` (v1, frozen at the end of this item): identities, routes, walls, per-account limits.
- **The rule engine:** classifies each request from its context (mostly the repo's remotes; a repo with any employer remote counts as employer for all of them), picks the identity, enforces walls and limits, and refuses anything unmatched. No OS code, so it's tested the same everywhere.
- **Sessions that serve both personas (D145):** a cloud or remote session has no persona of its own. Each request in it is classified by its repo, so one session can do personal and employer work side by side, each repo under its own persona's walls, identity and conduct. Employer work may read the personal workspace; nothing employer is written to it. A Remote Control session belongs to the machine it drives.
- **The rule tester and validator:** overlapping rules, unreachable identities and wall conflicts caught before saving.
- **Property tests (A4).**

**Built 2026-11-04 (engine side; the screens are item 10):**

- **The policy:** `crates/sy-access/src/policy.rs` reads the TOML and refuses any field the schema doesn't name. [`schemas/v1/policy.schema.json`](../../schemas/v1/policy.schema.json) is v1 and freezes when this merges. A test checks the two against each other, so they can't drift. The worked example is [`policy.example.toml`](policy.example.toml), with a made-up employer.
- **The checker** (`sy access check <policy>`) names what a schema can't:
  - an id, identity or device default that doesn't resolve;
  - two equally specific rules;
  - a service route that a wall would refuse on every request;
  - a device default that would break the off-device wall;
  - an identity no route reaches, or no device allows.
- **The rule engine** (`crates/sy-access/src/engine.rs`) decides one request and writes down each step. `sy access explain <policy> --url … | --service … | --default` prints those steps, and is the Rule tester's logic. It hands out nothing.
- **Property tests (A4):** about 60,000 random policies and requests on every test run. They show:
  - a wall is never crossed;
  - nothing unmatched is released;
  - an override always needs presence;
  - surface limits hold;
  - the order of a repo's remotes never changes the answer;
  - a checked policy never ties at request time.

  They found two gaps while being written, and both are fixed. A walled identity could serve a "default" request made from inside a repo no rule covers. And in a policy that was never checked, two rules with the same pattern let the file's order decide; that tie is now refused.
- **Personas and instances** were already in the model: persona files, with surface instances such as `claude-desktop@work`. The engine works on each identity's class. Tying persona files to the policy's classes comes with the screens (item 10) and placement (item 14).

**Choices made while building, approved by Sean 2026-11-04 ("confirm") as [D177–D181](../plan/decisions.md#d177):**
1. **`personal` is the open class.** Any other class (`employer`, or one you add) takes over a whole repo as soon as one of its remotes matches. A repo that two different walled classes claim is refused.
2. **A walled identity serves only a repo its own class claims.** In a repo no rule covers, only a personal identity can act, even with `sy as`. The one exception is a request from outside any repo with no target, which gets the device's default.
3. **Walls are two fixed names,** `cross-class` and `off-device`, not free text. They're always on; listing them in the file only says so.
4. **Push URLs count:** a remote's `pushurl` classifies the repo as well as its `url`. A remote URL the engine can't read refuses the request instead of being skipped.
5. **The policy file lives in the app's data folder on each device, never in git,** because an employer identity's routes name the employer's org.

### 4. The access process

- **`sy-access`,** its own program (D91), running as you from login: a launch agent on the Mac, a logon task on Windows, beside the tray service.
- **Its channel:** a socket in a folder only you can open, or a pipe only your account can open; versioned, strict, size-limited JSON-RPC, fuzz-tested.
- **Roles:** helper (may ask for a credential, subject to the rules), UI (manages everything, reads no secret), admin CLI (like UI, sensitive commands need presence).
- **The caller check** on every connection (D110 until builds are signed).
- **Fails closed:** stopped means every door hands out nothing and says how to fix it (S12).

**Built 2026-11-08, updates keep the app's answer** ([D202](../plan/decisions.md#d202); `crates/sy-access/src/daemon.rs`):

- **The problem:** since D198, every merge gives the Mac a new signed app, and the access process knows the app by its SHA-256. Without this, each update would lock the app out of "ask first" until you registered it again.
- **The fix:** after it signs the new build, the Mac's rebuild runs `sy-access register ui "<installed app's program>" --next "<new build's program>"`. That adds the new build's hash to the entry you registered, for the same installed path, before the build is offered. The program at that path may match either hash, so the build running now and the update both work.
- **What it can't do:** it never registers a program. With no entry for that path and role, it changes nothing and says how to register from your own terminal. It never takes a hash from the installed file unless that file already matched one the entry accepted, so a replaced program stays refused. At most two hashes are accepted per program, and the staged copy isn't accepted at its own path.
- **The app's own `sy` too ([D272](../plan/decisions.md#d272), 2026-11-17):** the Mac app carries a `sy` beside its service, the copy the agent apps' entries run. `scripts/rebuild-mac.sh` carries it forward the same way, with the helper role, so an install doesn't lock every `*-sy` entry out. You still register that `sy` once yourself.
- **Trust:** the rebuild runs from your own launchd timer, the same trust as its "register sy" step. An agent's `sy` stays a helper, so it still can't list or answer. The registry is no more writable than before: K2's named residual (a program running as you could edit `helpers.json`) is unchanged, and SP2's signature check is what closes it.

**Built 2026-11-04 (Mac and Linux; Windows with item 17):**

- **`sy-access`** is its own small program (1.8 MB), built from `crates/sy-access/src/main.rs`.
  - `serve` runs the process.
  - `autostart on` writes a launch agent (`design.snds.sy.access`) and loads it, so the process starts at login and again after a crash.
  - `register`, `helpers`, `status` and `ask` are its admin commands.
- **The channel** (`crates/sy-access/src/daemon.rs`): one JSON-RPC 2.0 message per line.
  - It uses a socket at `…/access/run/access.sock`. The socket is readable only by you (0600), and so is its folder (0700).
  - Lines over 64 KiB, unknown fields, the wrong `api` and requests before `hello` are refused.
  - It serves at most 32 connections at once, and closes one that's idle for 30 s.
  - A fuzz test sends it 20,000 mangled messages per run.
- **The caller check, D110's version:**
  - The caller must be your own user, from the socket itself.
  - Its program must be one recorded in `helpers.json`, by path and SHA-256, with the role it may have. The caller never names its own role, and never names the device.
  - A program changed since it was registered is refused.
  - The hash is remembered only while the file's identity and change time stay the same. Any rewrite or replacement changes the change time, so the program is hashed again.
- **Roles:**
  - a helper may `decide`;
  - the UI may `explain` and `policy.check`, and never gets a decision for a credential;
  - the admin may do both, and is the only role that may override with `as`.
- **D110:** only personal identities are released, whatever the policy says, until callers are checked by signature.
- **Fails closed:** a missing or broken policy, an unknown device, an unregistered caller, a timeout, or no process at all each give a refusal with a fix (S12).
- **Speed:** on Linux, release build, a full request takes p50 2.6 ms and p95 3.4 ms, including starting the asking program. A3's budget is 50 ms.
- **No credential is held yet.** A release names the identity; storage is item 6 and the doors are item 8.

**Still to do for item 4:**
1. **On the Mac:** run it as a launch agent. The Mac reads the caller's program path through `ps`, a stopgap.
2. **The signature check:** use SP2's check (audit token, then code signature) in place of path and hash. It closes a race in which a process id is reused. With that check in place, D110 can lift for employer identities, on your word.
3. **Presence** for the admin's sensitive commands, built with item 6's unlock.

### 5. Watch

The access plan's Phase 1, moved here by D95. It holds no secret and works before anything else in this stage.

- **Checks:** `gh`'s active account against the device's default; each token's validity, account, expiry and SSO status; commit identity in your registered repos; git config sanity; each surface's MCP config and connectivity; Vaultwarden's reachability, version and certificate; disk encryption; clock skew.
- **Where they show:** Health's one issue list (D84), the tray's states, and a notification per new problem, deduplicated.
- **`sy status`** and **`sy doctor`.**
- **Ships alone:** Watch can run on all three devices for its two weeks (A1) while Broker is built.

**Built 2026-11-04** (`crates/sy-access/src/watch.rs`). Watch looks and changes nothing. It never reads a token's value: it asks `gh` for its JSON status (which carries no token) and for one `/user` call's headers, and never for `--show-token`.

**The checks:**

| Check | Finds | Level |
|---|---|---|
| `watch.gh-token` | a `gh` account that can't sign in (expired or revoked), or a token that belongs to another login | high |
| `watch.token-expiry` | the active token expiring within the warning window (the policy's `expiry_warning_days`, 14 by default) | medium; high in its last day |
| `watch.gh-account` | `gh`'s active account isn't the device's default identity's | medium |
| `watch.git-credential` | git gets github.com's token from somewhere other than `gh`, so the two can disagree | low |
| `watch.commit-identity` | a repo commits as another identity's email, judged by the policy's routes | high |
| `watch.shell-leftovers` | a marked `# >>> sy-…` block left in a shell startup file | medium |
| `watch.clock` | the clock is more than 2 minutes off GitHub's | medium |
| `watch.disk-encryption` | FileVault is off (Mac) | high |
| `watch.policy`, `watch.access` | the access policy has errors; the access process isn't running | high; medium |

Two of these come straight from the night of 2026-11-03.
- A stale keychain token failed `git pull` while `gh` was signed in: `watch.git-credential` and `watch.gh-token` would each have said so.
- SP5's shell blocks outlived its teardown and hid the real `gh`: `watch.shell-leftovers` finds them.

**Where it shows:**
- **`sy status`:** one line per problem. It exits 1 when any problem is high or critical.
- **`sy doctor`:** each problem with its fix, plus what was and wasn't checked.
- **The tray service:** it runs Watch 20 s after starting, then every 30 minutes.
  - Each finding joins Health's issue list as a decision for you. No file is attached, and no agent is offered to draft a fix.
  - A new problem notifies once. The notification names no account unless Settings allows details, and never while locked.
  - The last report is kept in `…/access/watch.json`.

**Not yet:**
- MCP configs per surface, which come with the gateway (item 12);
- Vaultwarden, once that track is up;
- SSO state, which shows only on an org's own resources;
- Windows' disk encryption (item 17).

The two-week run on all three devices (A1) starts once this is on the Macs.

### 6. Secure storage

- **Mac:** Keychain items in Synapse's access group, this device only; two class keys wrapped by a Secure Enclave key. The personal class unlocks with your session; the employer class needs Touch ID, held for the presence interval (8 hours by default), then wiped.
- **Windows:** an encrypted vault file, not Credential Manager (any program running as you can read that); its keys behind a non-exportable TPM key; the employer class unlocks through the Hello passkey D93 already uses. The Windows PC holds personal identities only.
- **Builds on D93:** the device data key Stage 2 made stays; class keys are added beside it.
- **Memory hygiene:** locked pages, wiped on drop, types that can't be printed; no crash dumps. **Leak tests (A6).**

**Built 2026-11-08, code and tests; the keychain run is first run on Sean's Mac** ([D203](../plan/decisions.md#d203); `crates/sy-access/src/vault.rs`, `scripts/bundle-access.py`, [the Mac's steps](secure-storage-mac.md)):

- **The vault:** one sealed file per identity class (`access/vault/<class>.sealed`), XChaCha20-Poly1305 under that class's key. The class is in the associated data. Identities' names are sealed too. Each write goes to a temporary file first, then a rename.
- **What it keeps:** each identity's token and, after an MCP sign-in, what renews it. `sy-access token set` and the MCP sign-in keep a token when the policy names the identity, in that identity's class. A renewed token goes back where the old one was. `token clear` removes it from memory and the vault. A token is read back only from the class the policy names now.
- **Mac:** each class key is 32 random bytes, wrapped by a Secure Enclave key (ECIES, P-256). The wrapped key is a data protection keychain item in the access process's own default group, this device only. The personal class's Secure Enclave key opens with your session. Every other class's key needs presence (Touch ID or your password), and stays open for the presence interval (8 hours), then its key and its tokens are wiped from memory. This needs the signed bundle with its profile (`scripts/bundle-access.py`, bundle id `design.snds.sy.access`). A bare program gets `-34018`, and `status` names the fix.
- **Linux:** a key file per class in the access folder, readable only by you. Any program running as you can read it too, so it keeps the personal class only and refuses any class that needs presence.
- **Windows:** with item 17 (the TPM key and Hello, above). Until then tokens stay in memory there, as before.
- **Fails closed:** a file that doesn't open with this device's key is an error with a fix, never an empty vault. Without secure storage the process says that tokens are held in memory only.
- **Still to do:** locked pages and no crash dumps (they need `mlock` and `setrlimit`, which the workspace's no-`unsafe` rule keeps out for now), A6's leak tests on a running process, and the Windows half.

### 7. Sign-in and tokens

- **GitHub:** device flow through a GitHub App you register (D112), `gh` import, or a pasted token.
- **SSH:** generate or import a key per identity.
- **Identity pinning:** a sign-in to the wrong account is refused (S11). Tokens broader or longer-lived than an identity's limits are refused at sign-in.
- **Token lifecycle:** refresh before expiry; expiry flagged at least 7 days ahead.

**Built 2026-11-04, GitHub** (`crates/sy-access/src/signin.rs`):

- **Three ways in, one gate.**
  - The device flow through your GitHub App (D112). It waits as GitHub asks, slows down when told, and gives up when the code expires or you cancel.
  - A token imported from `gh` (`gh auth token`, read straight into a protected value).
  - A token piped in.

  Each one ends at `verify`:
  - The token must belong to the identity's own account (S11); a sign-in to any other account is refused.
  - It's refused if it carries a scope the policy refuses.
  - It's refused if it outlives `max_token_lifetime_days`, or never expires while that limit is set.
- **Refresh:** GitHub App tokens last 8 hours. A refresh is due in the last 15 minutes, and a rejected refresh says to sign in again.
- **Expiry warnings:** Watch flags expiry at least 7 days ahead, even if the policy asks for fewer.
- **Tokens never print.** A token is a `Secret`: it can't be printed, logged or serialized, and it's wiped from memory when dropped. GitHub's answer text and the token's own string are wiped once copied. The JSON parser's working copies are a residual, measured by item 6's leak tests (A6).
- **HTTPS** goes through `ureq`, using the operating system's trust store, so a company certificate authority works on the Work MBP.
- **`sy-access signin <identity> (--github-app <client id> | --from-gh | --token-stdin)`** runs one sign-in and its checks. Since D209, the access process keeps a token that passes (below).
- **Tests:** 8 against a stand-in GitHub (the device flow, refresh, S11, the limits, nothing printed), plus one real HTTP round trip on a local socket.

**Not yet:**
- ~~keeping tokens (item 6)~~ **built 2026-11-08** (below);
- ~~SSH keys per identity, which come with storage~~ **built 2026-11-08** (below);
- other providers (Linear's OAuth comes with the gateway, item 12).

**Built 2026-11-08, on the new storage** ([D209](../plan/decisions.md#d209); `crates/sy-access/src/ssh.rs`, `daemon.rs`, `main.rs`):

- **A sign-in is kept.** `sy-access signin <identity> (--github-app … | --from-gh | --token-stdin)` hands a token to the running access process only after `verify` passes: the identity's own account (S11), and within its scope and lifetime limits. The access process keeps it in the vault (item 6), in the identity's class. A token that fails `verify` is never kept.
- **A GitHub App token renews itself.** The device flow's refresh token is kept beside the token, marked as GitHub's kind of refresh. The access process renews it at GitHub's token endpoint in the token's last 15 minutes, when it's next asked for (an MCP server's token keeps its one-minute window). The renewed token replaces the old one in the vault. A refused refresh says to sign in again.
- **SSH keys per identity:** `sy-access ssh-key generate|import|remove|check <identity>`.
  - `generate` makes an ed25519 key with `ssh-keygen` in a scratch folder only you can open. The private half goes into the vault, sealed in the identity's class. The scratch file is overwritten and removed. The public half goes to `ssh/<identity>.pub`, and the command prints it to add to the identity's account.
  - `import --private <file>` does the same for a key you have. A key with a passphrase is refused, since it can't be loaded unattended. `import --public <file>` takes only the public key, for a key that stays in your own agent (D205's way).
  - `check` signs in to GitHub with only that key (`ssh -T`) and checks the greeting names the identity's own account. A key on another account is refused (S11), with which account to remove it from.
  - `remove` deletes both halves.
- **`sy ssh` with a kept key:** the private key never leaves the access process. `sy ssh` asks with the new `ssh.session`. Helpers name the request; only the admin CLI may name an identity, for `check`. The rules decide, as for `credential`, and the decision is logged as `ssh`.
  - For a released identity whose key is in the vault, the access process opens a session of its own SSH agent: a socket in its `run/agent/` folder (0700), open for 60 seconds. `ssh` is pointed at it with `IdentityAgent`, in place of any agent your config names, so a password manager's agent is no problem for routed hosts.
  - The agent lists only that key and signs only with it. Each signature is decided again and logged (`ssh-sign`), so D110 and the walls hold for each one.
  - It refuses adding, removing or locking keys, extensions, and every other message. No answer ever carries the private key: only the public key, a signature, or a failure.
  - Kept keys are Ed25519 only. A key of another type stays in your own agent, and a key in your own agent needs no session (D205's way).
  - D110 holds: an employer identity gets no session.
- **Tested** with OpenSSH 9.6:
  - a generated key's private half is in no file in plain, and a passphrase key is refused;
  - a helper can't keep keys or name an identity;
  - the agent's answers never contain the private key;
  - signing works only with that key and only when the rules allow; every other message is refused;
  - real OpenSSH lists the key through a session, signs with it (`ssh-keygen -Y sign`, checked with `check-novalidate`), and can't add a key or remove all keys;
  - each signature is in the audit log, and an employer repo gets no session.

  The GitHub App renewal was tested against a stand-in token endpoint, including after a restart.
- **Residual:** a program running as you that finds a session's socket in its 60 seconds can ask for signatures for the repo the rules already released, as it could use a token from the doors. Nothing it can send carries the key away.

**Your GitHub App (D112), when you're ready:**
1. Go to github.com → Settings → Developer settings → GitHub Apps → **New GitHub App**.
2. Name it something like `sy-access (snds)`. Homepage: your site or the repo. Callback URL: leave empty.
3. Tick **Expire user authorization tokens** and **Enable Device Flow**. Untick **Webhook → Active**.
4. Repository permissions:
   - **Contents: Read and write**
   - **Metadata: Read** (required)
   - **Pull requests: Read and write**
   - **Issues: Read and write**
   - **Workflows: Read and write**, only if agents should edit `.github/workflows`

   Nothing else.
5. **Where can it be installed: Only on this account.** Create it, then **Install App** on the repos you pick.
6. Copy the **Client ID** (it starts `Iv`). It isn't a secret, and no client secret is needed for the device flow.
7. Try it:

   ```bash
   sy-access signin gh-personal --github-app <client id>
   ```

### 8. The doors

| Door | For | How |
|---|---|---|
| `git-credential-sy` | git over HTTPS | The token through the helper's output pipe, never the environment or a file |
| Commit identity | Every commit | `includeIf` files written from the rules |
| `gh` shim | Anything that runs `gh` | The real `gh` with `GH_TOKEN` set for that one process |
| `sy ssh` | git over SSH | `ssh` with only the identity's key |
| `sy run -- <command>` | Other CLIs | Secrets placed from references like `sy://gh-personal/token` |
| `sy as`, `sy explain` | You | A one-off override (presence, logged, never across a wall); "why this identity" |

**Built 2026-11-04: git's helper and the `gh` stand-in** (`crates/sy-access/src/doors.rs`).

- **The access process's `credential` method,** for helpers only, and never with an override:
  - it decides as before;
  - for a release, it reads that identity's own account's token from `gh` at that moment, and keeps nothing;
  - the answer is wiped once written.

  Until secure storage (item 6), `gh` is the token source, so only GitHub identities have one. D110 still holds: an employer identity is refused before any token is read.
- **`sy git-credential get`** is git's door.
  - git passes the repo's path (SP1), and the helper runs in the repo, so the request carries every remote.
  - A refusal answers `quit=1`, so git tries no other helper and never falls back to a stored token. It fails with the reason.
  - `store` and `erase` keep nothing.
  - Tried with the real git (`git credential fill`) in a throwaway home folder: a personal repo got the personal token. Adding an employer remote made git stop with "refused: gh-personal is personal, and this repo is employer".
- **`sy gh -- …`** is the `gh` stand-in.
  - It reads the repo from `-R`/`--repo` or the folder.
  - It runs the real `gh`, found on PATH past the stand-in's own folder, with `GH_TOKEN` set for that one process.
  - A refusal runs nothing. `gh auth`, `help`, `config`, `--version` and `--help` pass straight through.
- **`sy access doors`** prints the install as commands to run, with how to undo it. It writes nothing; item 11's installer will write it with backups.
- **Watch knows the doors:**
  - git getting github.com's token from `sy git-credential` is healthy;
  - the installed `# >>> sy-doors` block isn't a leftover.
- **The test run found one bug.** git adds its operation after the helper's own arguments, so `--access <dir> get` had been read as operation `--access`. Fixed.

**Built 2026-11-08: commit identity, `sy ssh`, `sy run` and `sy explain`** ([D205](../plan/decisions.md#d205); `crates/sy-access/src/gitconfig.rs`, `ssh.rs`, `run.rs`).

- **Commit identity** is a small include file per identity in the access process's folder (`git/<identity>.gitconfig`). `sy access doors --apply` names each in the global config with `includeIf "hasconfig:remote.*.url:…"` (git 2.36 or later), for the https and SSH forms of each repo route, ignoring case.
  - The personal includes come first and every other class's after, so a repo with any employer remote commits as the employer identity, as the engine classifies it.
  - A class this device doesn't hold gets an include with an empty name, so git refuses to commit there instead of committing as the wrong person.
  - With git older than 2.36, or no device in the policy for this machine, they're left out and the preview says why.
  - Residual: `hasconfig` reads `remote.*.url` only. A repo whose employer remote is a push URL alone keeps the personal commit identity, though the credential doors still refuse the push.
- **`sy ssh`** is git's SSH command (`core.sshCommand`), set only in repos with a remote on a host the rules route.
  - It asks the access process (`decide`, as a helper) which identity owns the repo, then runs `ssh -F none -o IdentitiesOnly=yes` offering that identity's public key, `<access>/ssh/<identity>.pub`. The private key stays in the SSH agent; nothing secret passes through `sy`.
  - From your SSH config it carries only how to reach the host (agent socket, proxy, host name, port, read with `ssh -G`), never its keys.
  - It takes only what git passes (`-p`, `-4`, `-6`, `-o SendEnv=…`, the host, and git's own `git-upload-pack`, `git-receive-pack` or `git-upload-archive` with the repo's path). Anything else is refused.
  - No process, a refusal or a missing public key runs nothing.
- **`sy run -- <command>`** places tokens from references in the environment, such as `GH_TOKEN=sy://gh-personal/token`.
  - The reference names the identity you expect. `sy run` finds the context where the rules give that identity (this folder's repo, then the services it's routed for, then the device default) and asks the access process for its token there (`credential`). A reference can't pick an identity the rules wouldn't.
  - One reference refused, unreadable or without a token here, and the command doesn't run. Only the command's own process gets the values.
  - Until secure storage (item 6), only GitHub identities have a token.
- **`sy explain [<repo URL | folder>] [--service <name> | --default]`** shows the decision step by step, from the access process's own policy and this device, with its D110 hold on top. It defaults to the current folder, and hands out nothing and logs nothing. (`sy access explain <policy.toml>` stays the rule tester for a policy file being edited.)
- **Tested** with the real git (2.43) in a throwaway home folder:
  - a personal repo (owner in any case), an employer repo, and a repo with both, on the work Mac;
  - git refusing to commit in an employer repo on the personal Mac;
  - `sy ssh` set only for routed hosts;
  - a policy change re-installed and then uninstalled byte for byte.

  `sy ssh` and `sy run` were tested through a real socket with a stand-in `gh`. The test run found one bug: git's quoting of a path with a `'` in it was refused. Fixed.

**Built 2026-11-10: `sy as`** ([D211](../plan/decisions.md#d211); `crates/sy-access/src/daemon.rs` `credential.as`, `sy-access as`, `sy as`, `vault.rs` `confirm_presence`). Sean chose option (a): the admin role only, gated on presence. `sy as <identity> -- <command>` hands over to `sy-access as`, which asks the access process with the folder's remotes and the override. The rules decide first (never across a wall; D178 still holds), then you confirm with Touch ID or your password every time, then the use is logged, then the one command runs with the token in `GH_TOKEN` and `GITHUB_TOKEN`. It's refused in an agent's shell and without secure storage. Tests: only the admin role, every use asks, a walled identity is refused before anyone is asked, an unconfirmed override hands out nothing. **First real run is on Sean's Mac** (the Touch ID prompt can't run in CI).

**Not yet:**
- A per-project file of `sy run` references (the access plan's `[run.<tool>]`).

### 9. The audit log

Every decision: granted or refused, which program and surface asked, the target, the identity, the rule. Hash-chained, checked daily, never a secret value. **Activity** shows it, refusals first.

**Built 2026-11-04** (`crates/sy-access/src/audit.rs`):

- **What's recorded:**
  - every `decide` and `credential` the access process answers;
  - every caller refused at the door (an unregistered or changed program).

  Each entry holds the program that asked and its role, the surface, the target, granted or refused, the identity, the rule (or the refusal's reason), any wall, and whether it was an override. `explain` isn't recorded: it's the UI's rule tester, not a decision.
- **No secret, ever.** A test hands a canary token to git through the door, then searches the log for it. It isn't there.
- **Hash-chained.** Each line carries the previous line's SHA-256 and its own.
  - `audit.head` keeps the last entry's number and hash, so cutting lines off the end is caught too.
  - An edited, removed, reordered or cut-off entry is each caught and named.
  - One writer at a time, each line flushed to disk; tested with 8 threads writing at once.
- **Fails closed.** If a credential's grant can't be recorded, the credential isn't handed out.
- **Checked:** Watch verifies the chain on every run (`watch.audit`); a broken chain is critical.
- **Command:** `sy-access audit [--last n]` shows the newest entries, refusals first, then whether the chain holds. `--verify` checks it alone. Activity, the screen, comes with item 10.
- **Residual:** a program running as you could rewrite the log and its head together (T2, as for K14). Signing the head with the device key comes with item 6.

### 10. Personas & access screens

#### Connections, first slice (D146)

**Built 2026-10-26, read-only, ahead of the access process** ([D146](../plan/decisions.md#d146), proposed). Synapse becomes the one place any agent asks which connection a repo gets, before it can hand one out.

- **Settings → Personas & access** shows this device, the workspace's identities and owner rules as `devices.json` and `context-remotes.json` declare them, the rules and walls in plain sentences, and what this device holds: the logins `gh`'s config files name (the default folder, and `GH_CONFIG_DIR` when a process sets another) and git's global identity and credential helpers. Gaps are listed first, each with the command to run in your own terminal.
- **The handoff hook:** `sy access resolve <workspace> --repo <path|owner/name> [--family claude|cursor|codex|human|*] [--json]`, and the service's `access_resolve`. It asks the workspace's own resolver (`profile_resolve.py identity`), joins the answer to the identity's account and whether that account is signed in here, and returns the identity, account, commit author, conduct profile and credential route. Exit 0 ready, 1 refused by a wall, 2 undetermined (an owner no rule names, another host, no resolver), 3 the account isn't signed in here. `grant` is always `none`.
- **Workspace setup** (Settings → This device; [D147](../plan/decisions.md#d147), proposed): the app is your trigger for the workspace's installers. Agents ask with `sy setup request <workspace> <installer> --why …`; the screen lists each request with Preview and Dismiss. A preview (`setup_plan`) runs `installers.py … --plan`, which writes nothing, and shows the diff; Apply (`setup_apply`) writes a one-use approval for that diff in `~/.config/snds-workspace/control/approvals/` and runs `installers.py … --approval`, which refuses on any agent sign or a changed diff. From a preview you can let a `backed-up` installer run on its own (`setup_permit`); the service then runs matching requests every 30 seconds, while the installer scripts' fingerprint still matches. The screen also shows the pinned rules against the checkout and main, the doctor's read-only check through Health's tool runner (each drift line with a Preview), standing permissions and recent runs. The workspace's side, `--plan`, `--approval` and `APP_RISK`, is its own PR.
- **Tried on the Personal MBP (2026-10-26):** a real preview of `projects-pointer` shows drift in `~/Projects/AGENTS.md` and writes nothing; an approved run started from an agent's shell refuses on the agent's environment before reading the approval. An approved apply from the service itself waits for Sean's first run in the app.
- **What it never does:** read a token's value (a token written into `hosts.yml` is reported as a plain-text token, its value skipped), store anything, copy a rule, sign in, switch accounts or write git or `gh` config.
- **Code:** `crates/sy-access` (library; the access process of item 4 joins it later), `sy access`, the service's `access` and `access_resolve`, `app/src/components/PersonasSection.tsx`.
- **First run on the Personal MBP (2026-10-26):** the employer identity's account isn't signed in to `gh` here, so employer repos resolve to `not-signed-in`; and git's global HTTPS helper is `gh auth git-credential`, so a terminal push gets the active account whatever the owner.

The access plan's screens, in the app's place for them (D84): **Identities** (provider, class, devices, token status, last use; add, reconnect, remove), **Rules** with the tester ("Repos owned by snds on GitHub → Personal GitHub"), **Activity**. Overview's issues live in Health. **Devices** waits for Stage 6. By design, no secret is ever shown and there's no copy-token button.

**Built 2026-11-04, read-only (Sean: "read-only", "straight to code"):** Settings → **Identities & access**, with three tabs. Each tab has its own address (`?section=access&tab=rules`).

- **Identities:** each identity's provider, class and pinned account.
  - Whether it signs in, from Watch's last report: signs in, a problem in Watch's own words, or not checked yet.
  - When it was last used, and for what, from the audit log.
  - Whether this device holds its class, and whether it waits for signed builds (D110).
- **Rules:**
  - the checker's problems first;
  - each rule as a plain sentence, most specific first ("Repos owned by snds on github.com → gh-personal");
  - the walls, stated as always on;
  - which classes each device holds;
  - **Try a request:** a repo URL, a service, or a request from outside a repo, optionally from a folder (its remotes classify the repo), on this or another device. It shows each step of the decision. It hands out nothing and logs nothing.
- **Activity:** the audit log, refusals first, with a line saying whether the chain holds, and filters for refused, granted and identity.
- **No policy, or one that doesn't read,** is said plainly, with where to start.
- **Code:**
  - `crates/sy-access/src/screens.rs`;
  - the service's `access_identities`, `access_rules`, `access_explain` and `access_activity`;
  - `app/src/components/settings/AccessSection.tsx`;
  - sample data for the browser preview.
- **Checked:**
  - 5 tests on the screens' data;
  - the accessibility check (axe and APCA) on all three tabs, in both themes, with 0 serious or critical findings;
  - screenshots of each tab from the browser preview.
- **Not yet:**
  - editing the policy in the app;
  - ~~Add, Reconnect and Remove for identities (with item 6's storage)~~ **built 2026-11-08** (below);
  - Devices (Stage 6).

**Built 2026-11-08, connect, reconnect and remove** ([D210](../plan/decisions.md#d210); `crates/sy-access/src/connect.rs`, `app/src-tauri/src/identities.rs`, `app/src/lib/identities.ts`):

- **Who asks:** the app's shell, as the access process's `ui` role, as for "ask first" (D199). An agent's `sy` is a helper and can't see or change any of it. The background service never relays it. The access process runs every sign-in itself, so no token reaches the app. Its answers say only whether a token and an SSH key are on this device.
- **Each identity's row** adds what's on this device:
  - the token: kept and renewing, kept with its expiry, held until the process stops, locked until you confirm it's you (a presence class isn't opened just to show this), or not connected;
  - the SSH key: kept here, in your own agent, or none.
- **Connect** (or **Reconnect**, when something is already here):
  - **GitHub:** for an identity with `github_app = "<client id>"` in the policy, it starts the device flow. The row shows the code to type and the page to type it at. When you've typed it, the access process checks the token belongs to the identity's account and is within its limits (S11), then keeps it with its refresh token (D209). A sign-in to another account is refused, and nothing is kept.
  - **MCP servers** (a service `services.toml` names): the access process opens your browser itself and waits on the loopback address, then checks the workspace.
  - Reconnect keeps the old token until a new one passes.
  - An identity the app can't connect says what to do instead: name its GitHub App in the policy, or sign in from the terminal.
- **Remove** (confirmed in a dialog) forgets this device's token and SSH key. It never changes a rule.
- Every connect and remove is in the audit log, with who asked.
- **Tested:**
  - with a stand-in GitHub: the code shows, then the token is kept for the right account, and the view never carries it; another account is refused and nothing is kept; no `github_app` starts nothing and says how;
  - through `handle_line`: a helper is refused all three methods; Remove takes the token and the SSH key and is logged;
  - the app's shell over a real socket: refused as a helper, every identity listed as `ui`;
  - the page's words and commands (`npm test`), the build, and the design-system ratchet.

  The browser preview's sample connects `gh-personal` after a few seconds.


### 11. Install and uninstall

The shims on PATH, the credential helper and `sshCommand` in git config, and each app's settings, each backed up and recorded like the Surface installer's writes; `sy uninstall` puts every one back byte for byte (A11).

**Built 2026-11-04, for the doors** (`crates/sy-access/src/install.rs`, `sy access doors`).

**What it writes:**
- the `gh` stand-in, in the access process's own folder;
- the `# >>> sy-doors` PATH block, in `~/.zshenv` and at the end of `~/.zshrc`, where SP5 found it must go;
- in git's global config, the github.com helper (only `sy git-credential`) and `useHttpPath`.

**How:**
- **Plan, then apply.**
  - With no flag, `sy access doors` lists every change, including what the git helper replaces, and writes nothing.
  - `--apply` writes exactly that plan, and stops if a file changed since it was read. Anything written before the stop stays recorded, so uninstall still cleans it up.
- **Only a person applies or undoes it.** In a shell showing an agent app's signs (`CLAUDECODE`, `CURSOR_AGENT`, `CODEX_SANDBOX` and others, the same signs the workspace uses), it previews only.
- **Each write is backed up and recorded,** in the access process's folder (`installs.json`, `backups/`), never in the workspace.
- **`--uninstall`:**
  - restores each file from its backup when nothing else changed it, byte for byte;
  - when something did, takes out only what the install added and keeps your later edits;
  - for git config, puts the helper keys back as they were and keeps your other settings;
  - removes files the install created;
  - says to open a new terminal, because shells already open keep their PATH (SP5's lesson).
- **Tested** with the real git in a throwaway home folder: install, nothing to do the second time, a byte-for-byte uninstall, later edits kept, and a changed file stopping the install. It was also run end to end in the cloud: the preview, the refusal in an agent's shell, then apply and uninstall leaving `.zshrc` exactly as it was.

**Not yet** at the time: each app's settings, and one `sy uninstall` that also covers the Surface installer's writes. The app settings came with item 13 (the gateway's MCP entries, `sy access surfaces`); the one uninstall is below.

**Built 2026-11-08, one uninstall** ([D208](../plan/decisions.md#d208); `crates/sy-access/src/uninstall.rs`, `sy uninstall`):

- **What it covers:** every write the three installers recorded:
  - the doors (`sy access doors`): the gh stand-in, the PATH blocks, git's helper and the commit identity and `sy ssh` includes;
  - Synapse's MCP entries (`sy access surfaces` and the app's switch), user level and in each project's own configs, with their `info/exclude` lines;
  - the workspace's rules blocks and skills the Surface installer placed for each app (Settings → Agent apps).
- **List, then a person applies.** `sy uninstall` lists each write, newest first, with what made it and when, and writes nothing. `--apply` undoes them; an agent's shell is refused, as for the installers.
- **Newest first, across all three.** Each installer restores a file byte for byte only while it's exactly as that installer left it, and two of them can write one file. So the writes are undone one at a time, newest first, whoever made them: the later write goes back first, and the earlier one then finds the file as it left it.
- **The app's switch goes off first.** With "Keep these tools in every agent app" on (D197), the service would put the entries back within 5 minutes, so it's turned off before anything is undone. If it can't be turned off, nothing is undone.
- **What can't be undone stays recorded:** a file changed since it was written is yours, and says so. The doors' and the entries' records keep it, so it can be undone later. The Surface installer's, as in the app's Disconnect, is let go.
- **The records stay where each installer keeps them,** so `sy access doors --uninstall`, `sy access surfaces --uninstall` and Disconnect still work on their own.
- **The app's own uninstall waits for it.** `sy-service --uninstall` refuses while any write is still recorded, with the command to run. Their backups are in the data folder that `--purge` deletes, and an entry left behind would run a `sy` that's about to be deleted.
- **Checked:** 4 tests in a made-up home folder with the real git: all three installers undone byte for byte with the switch turned off first and the app's other settings kept; two installers' writes in one file going back newest first, each restored exactly; a hand-edited file kept and still recorded while your later lines stay; and a switch that can't be turned off stopping before anything is undone. A CLI test covers the list and the agent's-shell refusal.

**Not yet:** the access process's own login item (`sy-access`), which `sy uninstall` doesn't turn off.

### 12. The gateway

- **`sy mcp <service>`:** a tiny relay agent apps start like any local MCP server. It passes the app's folder and process chain; the access process picks the identity and opens the upstream connection.
- **MCP sign-in:** one OAuth client per identity, both protocol eras on `rmcp` (D69): discovery, dynamic registration, PKCE, loopback redirects, the client metadata document on the identity host (D75, D76).
- **Upstream modes:** remote with OAuth, remote with a bearer token, a local server process with the token in its environment only.
- **Tool policy per identity:** allow, deny, read-only, or ask first; an "ask first" arrives as a notification and the call waits for you (S8). The token never reaches the app or the model.

**Built 2026-11-04, first slice** (`crates/sy-access/src/gateway.rs`, `sy mcp`, `sy-access token`):

- **`sy mcp <service>`** is the relay an agent app starts as a local MCP server.
  - It asks the access process to open the service for its folder's repo, then only passes lines between the app and the access process.
  - It never holds a token.
  - A refusal goes to stderr and the relay exits. _(Since 2026-12-21: when an agent app runs it, the relay stays up instead. It answers `initialize` itself with the fix in its instructions, offers the tools it last saw for the service, answers each call with the fix, and asks the access process again on a backoff (1 s up to 5 min, and at once when a tool is called). Once access is back it replays the app's `initialize` upstream and sends `notifications/tools/list_changed`; the same happens when the access process restarts mid-session. Each try is a fresh `gateway.open`, decided and audited as before. See `crates/sy-access/src/relay.rs`.)_
- **The access process** decides the identity by the service's rule, under the same walls and D110, finds the token, and talks to the real server.
  - It speaks MCP's streamable HTTP: each message is POSTed with the bearer token, and the answer is JSON or an event stream.
  - It keeps the server's `Mcp-Session-Id`.
  - Endpoints are built in for Linear, GitHub and Atlassian, and can be overridden in `services.toml` in the access process's folder.
- **The tool policy,** per identity:
  - a tool matching `mcp_deny` is refused, and left out of `tools/list`;
  - with `mcp_writes = "deny"`, a tool the server doesn't mark read-only (`readOnlyHint`) is refused, and so is any tool called before the list is known;
  - with `mcp_writes = "ask"`, writes are refused too, with a sentence saying so, until the approval prompt exists, so nothing runs unasked.
- **Tokens, for now:**
  - `gh`'s, for GitHub's MCP server;
  - otherwise one handed to the running process with `sy-access token set <identity>`. It's read from stdin, admin only, held in memory, and gone when the process stops. It's never on disk and never printed. _(Since item 6, 2026-11-23: it's kept in the sealed vault when the access process has one, so it survives a restart; see [Secure storage on the Mac](secure-storage-mac.md).)_
- **Audit:** every gateway open, and every tool call the policy allows or refuses, is recorded.
- **Checked:**
  - 5 tests against a stand-in MCP server on a local port: pass-through with the bearer token and the server's session, event streams, denied tools hidden and refused, read-only and ask-first refusing writes but not reads, and `gateway.open` with a held token (refused before one is held, and refused in an employer repo).
  - An end-to-end run with the real programs, through `sy mcp linear` from a personal repo: the read ran, the write was refused, only the server saw the token, and all three decisions were logged.

**Built 2026-11-05, second slice** (`crates/sy-access/src/mcp_oauth.rs`, `approvals.rs`):

- **The MCP sign-in:** `sy-access signin <identity> --mcp`.
  - Discovery: the server's protected-resource metadata (RFC 9728) names its authorization server, whose metadata (RFC 8414) names the endpoints. The metadata must name the server it came from, and offer PKCE with S256.
  - A public client is registered on the spot (RFC 7591) with a loopback redirect on 127.0.0.1.
  - Your browser opens the sign-in page with PKCE, a random `state`, and the server as `resource`. An answer with the wrong `state` is ignored; the sign-in keeps waiting for 5 minutes.
  - **Pinned (S11):** before anything is kept, the server's `whoami` must name the identity's workspace (`workspace = "snds"`), or the sign-in is refused.
  - The tokens go straight to the running access process, in memory. Nothing is written to disk or printed.
  - Every endpoint must be https, except on the loopback address.
- **Renewal:** a token that's about to expire, or that the server refuses (401), is renewed once with the refresh token, and the call is sent again.
- **Ask first:** with `mcp_writes = "ask"`, a tool that may change something waits for your answer.
  - On the Mac, a dialog: "Allow once" or "Deny", with Deny the default.
  - Anywhere: `sy-access approvals` lists what's waiting; `sy-access approve <n>` or `sy-access deny <n>` answers.
  - No answer in 2 minutes is a no. An answer covers that one call only.
  - The arguments shown are labelled as the agent's words, unchecked, and cut to 400 characters.
  - The audit log records each call and who decided.
- **Checked:** 6 tests against a stand-in authorization server and MCP server: the whole sign-in with a forged answer ignored, the workspace check, a refused sign-in and a browser that never comes back, PKCE against RFC 7636's example, renewal through the access process, and ask first allowed, denied, timed out, and listed only for people (not helpers).

**Fixed 2026-11-05, after the first run on the Personal MBP:**

- The relay dropped its connection after 10 seconds of quiet. The answer limit for ordinary requests had carried over, so a slow "Allow once" looked like a failure (the issue was still created), and an idle app lost `linear-sy`. A relay now has no limit.
- An agent that called tools without listing them first was asked about every read. The gateway now looks up a tool it hasn't seen, once per connection, before deciding. A tool the server never lists still counts as a write.
- A refused caller was told to start the access process, which was already running. Each refusal now names its own fix: the full path, registering again, or the sandbox.

**Not yet:**
- the server's own event stream (GET);
- local server processes;
- ~~keeping tokens across restarts (item 6)~~ **built 2026-11-08** (§6);
- ~~answering "ask first" in the Synapse app~~ **built 2026-11-08** (below).

**Built 2026-11-08, ask first in the app** ([D199](../plan/decisions.md#d199); `app/src-tauri/src/approvals.rs`, `app/src/components/Approvals.tsx`):

- **Who asks:** the app's shell, as the access process's `ui` role, registered like any program: `sy-access register ui "<the app's program>"` from your own terminal, once. Each update from the Mac's rebuild carries over by itself ([D202](../plan/decisions.md#d202), below). An agent's `sy` is a helper, so it still can't list or answer; the background service never relays these calls.
- **Live:** the shell watches the list (`approvals.list` with `after` and `wait_s`). The access process answers when a call is added, answered or taken off, or after 20 seconds with nothing new.
- **Told, not interrupted:** a new call is a toast with Review, and a count in the rail ("Waiting for you"); a notification too while the window is behind others (the tool and service only, never the agent's words). Nothing takes the keyboard until you open the list.
- **The list:** each call's tool, service and identity, the agent's arguments labelled "The agent's words, not checked" and cut to 400 characters, and the time left of its 2 minutes. **Deny** comes first and has the focus; **Allow once** covers that one call.
- **The Mac's dialog** stays away while the app watches and picks the call up within 3 seconds; with no app watching it shows as before. `sy-access approve`/`deny` still work anywhere.
- **Audit:** each tool decision names where it was answered: in the app, in the Mac's dialog, or with `sy-access`.
- **Settings → Identities & access** says whether the app can answer, and if not, the command that lets it, with **Check again**. A refused app tries on its own only hourly, since the access process logs each refused caller.
- **Checked:** 4 `sy-access` tests (the watch returns on each change and not before; a late answer is refused; the dialog steps aside only for an app that picks the call up; the `ui` role watches and answers, a helper can do neither) and 5 `sy-app` tests, three against a real access process (a stopped process and each refusal read as what to fix; a helper caller can't list or answer; an unregistered app is told how to register; the `ui` app follows the list live and its answer is recorded as given in the app). The page's tests cover the countdown, the words and the client.
- **Only the Mac can show:** the notification and a click on it, the dialog stepping aside, and the registration of the bundled app.

### 13. Surfaces

- **The gateway's entries** (`sy mcp linear`, `sy mcp jira`, `sy mcp github`) placed in each app's MCP config by the Surface installer, reviewed once, recorded, removable byte for byte. The Stage 3 installer never wrote MCP config; this item adds it.
- **Drift:** a hand edit, or the app rewriting its own config, caught within a day with the fix offered (A9).
- **Hosted surfaces** (claude.ai connectors, cloud agents) as a checklist with reminder dates: they sign in on the vendor's servers, out of Synapse's reach. Per cloud environment, the checklist names the repos it attaches, the persona each falls under, and the GitHub connection each needs (D145): a Centric repo needs one that reaches Centric's org.
- **Where:** Agent apps, beside what each app already reads.

**Built 2026-11-07, first slice** (`crates/sy-access/src/surfaces.rs`, `sy access surfaces`):

- **The entries:** one per service the policy routes to a known MCP server (`linear-sy`, `jira-sy`, `github-sy`), each running `sy mcp <service>` by its full path.
- **Where:** the user-level MCP config of every agent app found here, from the catalog: Claude Code (`~/.claude.json`), Claude desktop, Cursor (app and CLI share one file), Gemini CLI, Windsurf, VS Code's Copilot, Copilot CLI, Amazon Q, and Codex (`~/.codex/config.toml`). Apps whose format differs (Zed, opencode, Goose, Amp, Continue, Cline) are listed as not supported yet; nothing is written for them.
- **Plan, then a person applies:** `sy access surfaces` shows every change and writes nothing; `--apply` writes it; `--uninstall` undoes it. An agent's shell gets the preview only.
- **Only our entries:**
  - A JSON config is edited as text: our members are added to the servers object and nothing else in the file moves, so `~/.claude.json`'s own state and key order stay as Claude Code wrote them.
  - Codex gets one marked block of tables at the end of its file.
  - A server of the same name that isn't Synapse's is left alone, and the plan says so.
  - A file that isn't plain JSON (comments, trailing commas) is skipped, never guessed at.
- **Undo:** each file is backed up and recorded in the access folder (`surfaces.json`). Uninstall restores the backup byte for byte when nothing else changed the file; when the app rewrote it since, it takes out only Synapse's entries, and only while they're still as written.
- **Drift (A9):** Watch's `watch.surfaces` finds an entry that's gone, edited, or runs a `sy` that isn't there any more, with the fix (`sy access surfaces --apply`). It also finds an entry whose `sy` was rebuilt since you registered it, which the access process refuses; the fix is the command that registers it again, run by you in a plain terminal.
- **Hosted connectors:** the plan reminds you that a claude.ai or ChatGPT connector for the same service bypasses the gateway (the first Mac run created SEA-50 that way), and where to turn it off.
- **Fixed on the way:** `sy access doors` and `sy access surfaces` printed the usage line when typed bare, as documented; both now run with no path.
- **Checked:** 8 tests on temporary configs shaped like the real ones (only our entries added, the file otherwise byte-identical; someone else's entry kept; byte-for-byte undo; undo after the app rewrote the file; a file the install made deleted; not-plain JSON skipped; Codex's block; drift), a Watch test, and a CLI test for the bare commands.

**Second slice, 2026-11-07:** Settings → Agent apps shows Synapse's entries in each app's config and whether each is still as placed, with the whole command to place or refresh them; each app's sheet lists its own. With D197's switch on, the service keeps them in every agent app by itself (a pass every 5 minutes; Disconnect all undoes it). `sy access surfaces --workspace <folder>` also places `sy-health`, Synapse's Health server for that workspace (D194), in every supported app, Codex included. **Not yet** at the time: the hosted surfaces checklist, and project-level configs (`.mcp.json`). Both are built below.

**Built 2026-11-08, third slice** (`crates/sy-access/src/hosted.rs`, `sy access hosted`, `sy access surfaces --project`; [D200](../plan/decisions.md#d200), [D201](../plan/decisions.md#d201)):

- **The hosted surfaces checklist (D200).** `sy access hosted` lists, and Settings → Agent apps shows:
  - one item per vendor connector, claude.ai's and ChatGPT's, for each service the gateway routes: "turn it off";
  - one item per cloud environment you list in `hosted.toml` in the access folder ([example](hosted.example.toml)). For each repo it attaches: its persona (the policy's class), the identity its route picks with that identity's account, and the GitHub connection it needs. A repo whose owner the environment's GitHub connection doesn't reach is a problem: a Centric repo needs a connection that reaches Centric's org. A mixed environment is allowed (D145).
  - **Reminder dates:** each check holds 30 days. `sy access hosted --done <item>` (or the app's button) records that you looked today; `--on` records a connector that's still on, which is a problem until it's off. Checks go in `hosted-checks.json`, so your `hosted.toml` is never rewritten. Only a person records one.
  - **Watch** (`watch.hosted`): once the checklist is started, an item past its date is a low finding, and a problem a medium one.
- **Project configs (D201).** `sy access surfaces --project <folder>` does for a project's own configs (`.mcp.json`, `.cursor/mcp.json`, `.vscode/mcp.json`…, for the apps found here) what the user-level run does:
  - only the services whose route covers that repo, so a personal repo's config never names an employer service;
  - a config git tracks is left alone: the entry's full path to `sy` would go to everyone who clones it;
  - a config Synapse writes goes in the repo's `info/exclude`, unless git already ignores it; uninstall takes the line out;
  - drift names the project, so Watch's fix places it there again.
- **Going around the gateway:** both runs now name a server in a config that reaches a routed service's endpoint directly (a hand-added Linear server, say), with the fix.
- **Checked:** 8 checklist tests (dates, reminders, a connector left on, each repo's persona, identity and connection, an environment that doesn't say what it reaches, the example file, checks recorded without rewriting the list), 5 project tests on real temporary git repos (a tracked config left alone; a written one kept out of git and taken out cleanly; one git already ignores; each repo's services; a direct server), a Watch test, a catalog test for project configs, and 4 app tests for the checklist's order and words.

**Not yet:** project configs in the app (the command only); the formats listed above.

### 14. Persona-aware placement

Each instance gets only its persona's rules block, pointer skills and gateway entries. Two Claude desktop installs, one per persona, each routed correctly (A8). The installer's records gain the instance and persona each write is for.

**Built 2026-11-08** (`crates/sy-surface/src/instances.rs`; [D204](../plan/decisions.md#d204)):

- **Instances** are listed per device in `instances.toml` in the access folder ([example](instances.example.toml)): `claude-desktop@work`, its persona, and for a second install, its own folder and the app's usual folder it stands in for. The persona's class comes from the file or from `personas/<persona>.md`. Two instances of one app reading one folder are refused, since they can't be told apart.
- **Gateway entries:** `sy access surfaces` and the D197 keeper place one set per install. An instance gets Health and only the services routed to an identity of its class: in the example, the home install gets `linear-sy`, the work install `jira-sy`. An app with no instance listed stays one install for every persona, as before. An app that shares a file with an instance (Cursor's CLI) shares its persona. The plan says which install each file is for, and which instance has no MCP config in its folder.
- **Rules and skills:** the Surface installer plans an instance by its id (`surface: "claude-desktop@work"`). It writes to the instance's own folder, its block names the persona, and a skill whose frontmatter names another persona is left out. A place the instance shares with the usual install is left alone.
- **Records** carry the instance and persona: the gateway's (`placement`) and the installer's (`surface_instance`, `persona`; `install-record.schema.json` gains `persona`).
- **Checked:** 6 instance tests (two installs each in its own folder, the usual install with and without an instance, refused lists, a shared file, the example), an installer test (own folder, the persona in the block, another persona's skill left out, records, a clean undo), and a placement test (two Claude desktop installs and a shared app, each with only its persona's services; records; undo).

**Not yet:** instances in the app's screens (they're listed by hand); A8's run with two real Claude desktop installs (Sean's Mac); the off-device wall in the plan (the access process still refuses an employer identity on a personal device at request time).

### 15. Sealed facts

- **The persona store:** sensitive values, `age`-encrypted (D73, D77) under the persona's key, outside git, in the app's data folder; per device until Stage 6 (D111).
- **Sealed slots:** in plain files a sensitive specific becomes a slot with a generic stand-in; the facts engine resolves it on this device, for you, in the app.
- **The write guard:** the writer refuses any write that puts a sealed value into a plain file, whoever asks: the app, an agent's proposal, a merge (A10).
- **The Library** shows a slot's stand-in, and its value when unlocked.
- **Not here:** moving the workspace's existing sensitive specifics into slots is D65's cleanup, after Stage 3; this item builds what it needs.

**Built 2026-11-08** (`crates/sy-write/src/sealed.rs`, `crates/sy-service/src/sealed.rs`, `sy sealed`; [D207](../plan/decisions.md#d207)):

- **The persona store:** `sy sealed init <persona> --key <age1…>` makes it in the app's data folder (`sealed/`, private to you). It has its own persona key, sealed to each key you give: the device key, and a recovery key. `sy sealed set <persona> <node.field>` reads the value from stdin and never prints it. The index beside the store names slots only. Nothing on disk holds a value in plain text.
- **Sealed slots:** the model's `<!-- sy:sealed node.field -->stand-in<!-- /sy:sealed -->` markers are read (`sy sealed slots <file>`). With an open store, each resolves to its value.
- **The write guard (A10)**, inside the writer's apply, so it covers proposals, agents' fixes, the Library's editor, merges and imports:
  - a write that adds a sealed value to a file is refused, naming the slot and the file and never the value;
  - a file that already had it can still be edited;
  - case is ignored;
  - while a store exists and is locked, the service refuses writes into the workspace (it can't check them); unlocked, it opens each store with the device key and arms the guard.
- **The sweep (A10):** `sy sealed sweep <workspace>` lists every file git tracks, with each line where a sealed value sits in plain text, and exits 1 if any does.
- **Checked:** 4 store and guard tests (sealed with either key and nothing on disk in plain text; slot names and short values refused; slots and their stand-ins, with markers in code skipped; the guard through apply, on another root, locked, and the sweep), and a service test (no store, locked, unlocked, a key that can't open it).

**Not yet:** the Library showing a slot's value when unlocked, and the service unlocking at all. Both need the device key's provider (item 6, Lane A; Touch ID on Sean's Mac). Until then a store, once made, keeps the app's writes waiting. Also not yet: an agent session seeing values (the agent bridge, Stage 5); sharing a store between devices (Stage 6, D111).

### 16. The Integrations screen

Per persona: each MCP server, CLI and API connection, its account and status, and the gateway's tool policy. **Externals** (D108): add from an npm name or a git URL, update in place, roll back, remove with a reason, each as a reviewed plan from the workspace's `externals.py`, applied with the exact pin you saw and refused if the plan changed. Jira tickets, today links only, become readable through the gateway.

**Built 2026-11-08** (`crates/sy-access/src/screens.rs` `integrations`, `crates/sy-service/src/externals.rs`, Settings → Integrations; [D206](../plan/decisions.md#d206)):

- **One list per persona (D113):**
  - each MCP server the gateway routes (`linear-sy`…), with the identity and account it uses, its status from Watch, the gateway's tool policy in words ("Writes wait for your OK", "Never: delete_*"), and the agent apps whose config holds its entry;
  - `gh` and `git` through the doors, for each GitHub identity.
  - A class this device doesn't allow isn't listed, only named: employer connections show on the Work MBP only. A device the policy doesn't name sees the personal list.
- **Externals (D108):** the workspace's own `09-tools/externals.py --json` lists them, plans each change, and applies it.
  - Add from an npm name or an https git URL, update (to a version or the latest), roll back, install on this device, or remove with a reason.
  - Each change is reviewed first: the manager's plan and the exact pin it resolved. Apply sends the same arguments with `--yes --expect-plan <its hash>`, so it's refused if anything changed.
  - It runs only while you trust the manager at its current hash (D206; `sy harness trust-tool <workspace> externals`, which now accepts it). Until then the screen shows that command.
  - The service checks every argument itself and gives the manager only the environment it needs.
- **Checked:** an Integrations test (per persona, employer hidden off its device, tool policy in words, no policy), 3 externals tests (every argument checked, including option-looking and credential-carrying values; the apply carries the review's hash; a stand-in manager answers in JSON and sees only the kept environment), a harness test (the manager can be trusted, another plain tool can't), and 5 app tests.

**Not yet:** Jira tickets through the gateway (they need a signed-in Jira identity, Sean's, on the Work MBP); the manager's other add flags (`--mcp`, `--skill`, `--bin`, `--run`) in the form, so those stay in the terminal; a CLI or API connection that isn't GitHub's.

### 17. Windows parity, 18. Rollout, 19. Scorecard

- **Windows:** every exit test on the Windows PC, personal identities only.
- **Rollout, in the access plan's order:** the Personal MBP with personal identities; then the Windows PC; then the Work MBP with both classes, after a clean week (your employer's IT approval is confirmed, 2026-10-14). Then two weeks of daily use (A1, A2).
- **Scorecard:** `scripts/scorecard.py --stage 4`, counts only.

## Decisions (proposed 2026-10-19)

D109–D113 approved by Sean 2026-11-04 ("confirm"), as written below.

| ID | Decision | Why | Rejected |
|---|---|---|---|
| D109 | **The order:** personas and the rules first; Watch ships on its own as soon as the access process runs; then Broker, personal identities on the Personal MBP first; then the gateway; sealed facts in parallel with the gateway. | Each step is useful alone, and Watch needs no secret, so its two weeks start early. | The access plan's strict phase gates (slower); everything at once |
| D110 | **Until builds are signed,** the access process accepts only its own helpers, checked by their install path and a SHA-256 recorded at install, and only personal identities are brokered. Employer identities wait for signed builds and the code-signature check (SP2, D94). | Apple's membership is still blocked, and the caller check rests on signatures. A hash in a file you can write is weaker against malware running as you, so it guards personal accounts only. | Waiting for signing to start Broker at all; trusting any caller |
| D111 | **Sealed facts stay per device until Stage 6.** A device that needs a value has it entered there, or opened from a passkey-encrypted file you carry. Nothing syncs before the fleet's keys exist. | Sync needs the fleet key and enrollment (Stage 6). | Syncing through the workspace's git (a sealed value would sit in git, even encrypted) |
| D112 | **GitHub sign-in is a private GitHub App you register** under your own account: the device flow, short-lived user tokens with refresh, fine-grained to the repos you pick. Synapse's own registrations wait for product work (Stage 7). | It's the access plan's GitHub route, and only you can register it. | A classic OAuth app (broad scopes); pasted tokens only |
| D113 | **One Integrations list per persona** holds the gateway's servers, CLIs and externals (D108). Employer entries exist on the Work MBP only. | One place for every connection, and the walls the rest of the stage keeps. | Externals on their own screen |
| D145 | **A cloud or remote session serves both personas,** each request classified by its repo (Sean, 2026-10-23: "allow for remote sessions to allow for both kinds of work"). A mixed session is allowed; employer work may read the personal workspace and never writes employer content to it; either vendor account may run marked employer work. Remote Control follows the machine it drives. **Approved by Sean 2026-10-23** (his four answers); the workspace's rules already carry it (P37–P39). | The work happens where he is, and the repo already decides the walls everywhere else. | One persona per session; employer sessions on the Centric account only; no employer work in the cloud |

## What you'll be asked for

- ~~Your go for this stage~~ (given 2026-11-02), and ~~to confirm or change D109–D113~~ (confirmed 2026-11-04).
- **An Apple team** (the free Personal Team first): SP2 and SP3, and with them the employer class (D110).
- **A GitHub App** registered under your account (D112); Claude gives the exact settings.
- **Sign-ins:** each identity once (GitHub, both Linear workspaces, Jira) as items 7 and 12 land; employer ones on the Work MBP only.
- **Windows PC time:** SP3, SP6, then every exit test (items 2, 17).
- **Two weeks of daily use** on all three devices (A1, A2).
- **The Vaultwarden track** stays yours and independent; Watch checks it once it's up.
