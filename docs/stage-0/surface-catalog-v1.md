# Surface catalog v1

**The catalog is the list of every app an agent can work in, and where each one reads its instructions.** The surface installer ([architecture §9](../plan/02-architecture.md)) uses it to put rules, skills and tool connections in the right place for each app. The file is [`catalog/surfaces.json`](../../catalog/surfaces.json), checked by [`schemas/v1/surface-catalog.schema.json`](../../schemas/v1/surface-catalog.schema.json).

**Status (2026-10-14):**

- The catalog lists 39 surfaces and 90 read locations.
- 11 locations are verified on this Mac.
- Windows is unverified until we test on Sean's PC.

## What's in it

| Measure | Count |
|---|---|
| Surfaces | 39 |
| Ways to detect an install | 66 |
| Read locations | 90: 44 user, 44 project, 2 admin-managed |
| Locations Synapse can write | 46 whole files, 33 merges into an existing config |
| Locations that need a guided step | 8, for settings that only exist on an app screen |
| Locations Synapse never writes | 3: two admin-managed files and Obsidian's own settings |
| Surfaces with session markers | 16, carried over from the workspace (how a running session knows which app it's in) |
| Verified on macOS | 11 |
| Verified on Windows | 0 |
| Locations marked "Confirm on install" | 17, where vendor docs are thin or recent |

**Surfaces by kind:**

| Kind | Count | Examples |
|---|---|---|
| Command-line agents | 12 | Claude Code, Codex, Gemini CLI, Copilot CLI, Aider, OpenCode, Goose, Amp, Grok Build |
| Editors | 3 | Cursor, Windsurf, Zed |
| Editor extensions | 5 | Copilot in VS Code, Continue, Cline, Roo Code, Cody |
| Desktop apps | 6 | The Claude desktop app, ChatGPT, Perplexity, Microsoft Copilot, Msty, Cherry Studio |
| Cloud agents | 4 | Claude Code on the web, Cursor background agents, Codex cloud, the Copilot coding agent |
| Web, browser and other MCP clients | 3 | Web chat, Claude in Chrome, any other MCP client |
| Local models | 4 | Ollama, LM Studio, Jan, GPT4All |
| People | 2 | Obsidian, and a person at a plain terminal or git app |

**How much each app can take in (coverage):**

| Coverage | Meaning | Count |
|---|---|---|
| full | Rules, tool connections, and often skills and hooks, all from files | 15 |
| repo-only | Reads only what's in the repo (cloud agents) | 5 |
| rules-only | Instruction files only | 3 |
| mcp-only | Tool connections from a file. Rules and skills need a guided step. | 2 |
| guided | Everything goes through the app's own settings screen | 9 |
| inventory | Listed so Synapse knows it's there. Nothing to install. | 5 |

## How it was built

1. **Started from the workspace's `surfaces.json`:** 22 surfaces with session markers and adapters.
2. **Added detection from `wsx scan`:** app bundles, commands, folders, editor extensions and local model ports.
3. **Added read locations from vendor docs:**
   - each location's level (admin-managed, user, project)
   - what it accepts (rules, skills, MCP, commands, hooks, agents, settings)
   - the file format, how Synapse may write it, the config key for merges, and any size limit

**Every workspace surface maps to a catalog entry.** A new `aliases` field records the mapping, so the import can check it in code:

| Workspace id | Catalog entry |
|---|---|
| `claude-chat` | `web-chat` |
| `claude-chat-desktop` | `claude-desktop` |
| `other-local-agents` | `opencode`, `goose`, `amp`: one entry per tool, since each reads different places |
| `human` | `human` |
| The other 18 | The same id |

**Schema changes, all additive:**

- more kinds of surface and more coverage levels
- a `detect` list
- per-location `accepts`, `format`, `writable`, `key`, `limit_bytes` and `verified`
- `avoid`, `aliases` and `sources`

**`avoid` lists files Synapse never creates:** `.cursorrules`, `.windsurfrules` and `.clinerules`. Each can hide `AGENTS.md`, because some apps read only the first instruction file they find.

## What "verified" means

**A location is verified on an OS only when the probe found it on a real install.** That means two things:

- The app was detected on that machine.
- The file or folder was there.

**A miss doesn't change anything.** It isn't proof the app ignores that place. Usually it means you haven't used that feature yet.

**This is weaker than proof the app loads the file.** The strong proof is the test signal. The installer writes the rules, starts the app, and checks that `[workspace: LOADED` appears. That comes with the installer's writes (Stage 3), on every install.

**Project locations never set the flag.** The probe reports them as "in use" in the workspace snapshot (33 of them), which only shows that the workspace follows that convention.

## The probe

[`scripts/surface-probe.py`](../../scripts/surface-probe.py) checks one machine against the catalog.

**What it does:**

- It asks whether each path exists, and its size.
- It looks commands up on PATH.
- It reads an app's version from the app bundle's own `Info.plist`.
- With `--endpoints`, it tries a connection to a local model's port on this machine, without sending or reading anything.

**What it never does:** open a config file. App configs can hold tokens.

**Where results go:**

- The full results (which apps are installed, versions, file sizes) are machine details. They go to `~/Projects/synapse-sandbox/` and are never committed.
- With `--apply`, the only change to the catalog is setting `verified.<os>` to true.

**It is idempotent.** A second `--apply` run changed nothing, byte for byte.

## Results on the Work MBP (macOS)

**10 of 39 surfaces are installed here:**

- Claude Code
- the Claude desktop app
- Cursor and the Cursor CLI
- Codex
- VS Code
- the Copilot CLI
- ChatGPT, Perplexity and Obsidian

No local model server was running.

**11 locations verified:**

| Surface | Verified locations |
|---|---|
| Claude Code | `~/.claude/CLAUDE.md`, `~/.claude/skills/`, `~/.claude/settings.json`, `~/.claude.json` |
| Claude desktop app | `~/Library/Application Support/Claude/claude_desktop_config.json` |
| Cursor | `~/.cursor/hooks.json` |
| Codex | `~/.codex/AGENTS.md`, `~/.codex/config.toml`, `~/.codex/hooks.json`, `~/.codex/skills/` |
| VS Code (for Copilot) | `~/Library/Application Support/Code/User/mcp.json` |

**7 misses on installed apps,** all features not set up yet:

- **Claude Code:** the admin-managed settings file, and the `commands/` and `agents/` folders.
- **Cursor:** its user `mcp.json`.
- **VS Code:** the user `prompts/` folder.
- **Copilot CLI:** its `mcp-config.json`.

They stay unverified.

**`~/.codex/AGENTS.md` is 1.7 KB.** That is well under Codex's 32 KiB limit, so the probe flagged nothing as over a limit.

**Fixed because of the probe:**

- **Claude Code on Windows** was detected by the Claude desktop app's path. It now uses its own install path, `%USERPROFILE%\.local\bin\claude.exe`, matching `~/.local/bin/claude` on this Mac.
- **ChatGPT's data folder** was a guess, and the guess was wrong. Detection now uses the app alone.
- **Codex** is installed here as `~/.codex` without `codex` on PATH, which fits a CLI installed through a Node version manager. Detection now also covers its editor extension. A note says the folder alone counts as detection.

## Windows (pending Sean's PC)

**There are 75 file locations a Windows install could check,** marked `any` or `windows`. None is verified yet.

**When we do the Windows spikes:**

1. Clone the repo on the PC.
2. Run the probe there with `--apply`.
3. Commit only the `verified.windows` changes.

The probe already handles Windows paths such as `%APPDATA%` and `%LOCALAPPDATA%`. I'll give you the exact commands then.

## Known limits

- **Settings that only exist on an app screen** need a guided step: user rules in Cursor, project knowledge in the Claude desktop app and ChatGPT, and web chat. The installer will give copy-ready text and the steps.
- **Vendor locations change.** Each entry lists its sources. The 17 "Confirm on install" locations are the ones to check first when an app updates.
- **Two personas in one desktop app** (Sean's original problem): the catalog records one config folder per app. Whether an app supports separate profiles is a per-app question for the access module, not answered here.
- **Locations change between versions,** so per-version locations are out of scope for v1. The probe records versions locally for later.

## What uses it next

- **The standards check (Stage 0, item 4)** records the current `AGENTS.md` and MCP versions these locations rely on.
- **The installer** reads it for detection and the read-only Agent apps screen (Stage 2). It then writes from it, keeps install records, and runs the test signal (Stage 3).
- **The access module** uses detection and markers to find which persona and which app a session belongs to.
