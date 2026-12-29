# sy-sources: the sources engine on its own

`sy-sources` runs every operation on `sources.lock` without the Synapse app or its service. Warpcore uses it when Synapse isn't installed, and any agent can use it as an MCP server. It is built from `crates/sy-sources` for macOS, Windows, and Linux.

## How it behaves

- **Every change is a proposal.** A command that would change the workspace saves a proposal and writes nothing. `sy-sources apply <workspace> <id>` writes it, and `sy-sources undo <workspace> <id>` takes it back exactly.
- **Proposals live where Synapse keeps them**: the folder beside the workspace's index in Synapse's data folder. With Synapse installed, they show in its review. Without it, that folder is the engine's own.
- **The same methods as Synapse's service.** `sy-sources call <workspace> <method> '<json>'` runs any of them by the service's name (`sources_*`, `adopt_*`), so a caller talks to either the same way. `sy-sources methods` lists them.
- **No new tokens.** Git uses the device's own git and credential helper. Marketplace and MCP registry reads are public HTTPS.
- **The adopt gate is the same.** An adoption is fenced exactly as the service fences it (`sy_sources::adopt_fence`, which the service now calls).

## Looking inside

`look` says what a repository holds before anything is connected: skills, command-line tools, packages (npm and PyPI), MCP servers, docs and examples. Each part names its permission group (`reads`, `changes`, `runs`, `sends`) and its own licence. When the README installs its skill from another repository of the same owner, that one is read too. A repository of another owner is only named.

It also returns what the checks found. Each check is `ok`, `warn`, `stop` or `unknown`, with the files behind it. Hidden text in a skill, or nothing usable, is a `stop`. npm, PyPI, OSV and GitHub are asked too, by public package and repository names only: who publishes each package, whether the version people would get has a known security problem (a `stop`), and whether the repository is archived or hasn't changed in two years. What the files can't answer, or a service that doesn't reply, is `unknown`, never a pass. Nothing in the repository runs.

## Working offline

Every part keeps a copy, so an integration works without its source. A licensed skill's copy is in the workspace. The rest are on the device, in `~/.config/snds-workspace/copies/<key>`, at the version in the lock: linked skills, docs, tools, and npm and PyPI packages with all they need. npm packages share one npm cache for each integration, so `npm install --offline --cache <folder>` works from it. A hosted connection has none, since it lives online. npm's scripts are off and pip takes only ready-built packages, so making a copy runs nothing.

`~/.config/snds-workspace/usable-parts/<key>.json` says which parts wait for an answer on this device, for the workspace's own tools to read. The key is the first 16 hex characters of the SHA-256 of the workspace's full path.

`sources_check` also checks each integration once a day and makes any missing copy. So does Synapse's service.

## Commands

| Command | Method | Effect |
|---|---|---|
| `list <ws>` | `sources_lock` | reads |
| `items <ws> <source>` | `sources_offered` | reads |
| `look <ws> <location> [--ref R]` | `sources_look` | reads |
| `call <ws> sources_reach '{…}'` | `sources_reach` | reads |
| `call <ws> integrations_list` | `integrations_list` | reads |
| `call <ws> integrations_add '{…}'` | `integrations_add` | proposes |
| `call <ws> integrations_set '{…}'` | `integrations_set` | proposes |
| `call <ws> integrations_order '{…}'` | `integrations_order` | proposes |
| `call <ws> integrations_gallery '{…}'` | `integrations_gallery` | reads |
| `call <ws> integrations_scan` | `integrations_scan` | reads (keeps what it found on this device) |
| `call <ws> integrations_approvals` | `integrations_approvals` | reads |
| `call <ws> integrations_approve '{…}'` | none: only the person approves | proposes |
| `call <ws> integrations_check` | `integrations_check` | reads |
| `call <ws> integrations_update '{…}'` | `integrations_update` | proposes |
| `call <ws> integrations_hold '{…}'` | `integrations_hold` | proposes |
| `call <ws> integrations_unlock '{…}'` | none: only the person unlocks | proposes |
| `call <ws> integrations_copies` | `integrations_copies` | reads (downloads to this device) |
| `call <ws> integrations_fit '{…}'` | `integrations_fit` | reads (notes what led, and corrections, on this device) |
| `call <ws> integrations_answer '{…}'` | `integrations_answer` | reads (notes the answer on this device) |
| `call <ws> integrations_part '{…}'` | `integrations_part` | reads |
| `call <ws> integrations_remove '{…}'` | `integrations_remove` | proposes |
| `connect <ws> <location> [--kind K] [--ref R]` | `sources_connect` | proposes |
| `adopt <ws> <source> <item> [--link] [--place P]` | `adopt_preview` | reads (the gate) |
| `adopt … --hash H [--consent A,B]` | `adopt_propose` | proposes |
| `park`, `unpark`, `archive`, `restore`, `purge`, `refetch <ws> <source> <item>` | `sources_park` … `sources_delete`, `sources_refetch` | proposes |
| `forget <ws> <source> <item> <name>` | `sources_forget` | proposes |
| `disconnect <ws> <source> [--linked snapshot\|archive]` | `sources_disconnect` | proposes |
| `listen <ws> [--all]` | `sources_check` | proposes updates |
| `drift <ws>` | `sources_drift` | reads |
| `export <ws> [--formats …]` | `sources_export` | proposes |
| `scan <ws> [--no-claude]` | `sources_scan` | proposes |
| `proposals <ws>` | `proposals` | reads |
| `apply <ws> <id>`, `undo <ws> <id>` | `apply`, `undo` | writes |

Add `--json` to any command for its full answer.

## MCP

`sy-sources mcp <workspace>` serves each method as a tool on stdio. Reading tools are marked `readOnlyHint`. Tools that save a proposal are neither read-only nor destructive, since they write nothing in the workspace. `apply` and `undo` are `destructiveHint`, so an agent host asks the person first.
