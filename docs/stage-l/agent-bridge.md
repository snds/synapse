# The agent bridge

Stage L item L1.2, [plan 18 §3.1](../plan/18-workspace-layers.md#31-agent-chat-on-every-screen), threat LS9, Stage L T16.

**In short:** Synapse runs no model of its own.
The bridge starts the agent app the person connected, with Synapse's MCP tools attached and the chat's item as context.
Each app runs on its own account.
The bridge never sees a token.
The code is `crates/sy-service/src/bridge/`.

## The agent apps

| App | How it runs | Its account | Its key, when it has an identity |
|---|---|---|---|
| Claude Code | `claude -p`, headless | its sign-in folder (`CLAUDE_CONFIG_DIR`) | `ANTHROPIC_API_KEY` |
| Claude Agent SDK | your own script (`command`), which prints the SDK's messages as JSON lines | its sign-in folder (`CLAUDE_CONFIG_DIR`) | `ANTHROPIC_API_KEY` |
| Codex CLI | `codex exec --json` | its sign-in folder (`CODEX_HOME`) | `CODEX_API_KEY` |
| Ollama | the bridge talks to it over `/api/chat` and runs the tools itself | none: it runs on this machine | none |
| Any MCP client | on its own; the bridge gives it the server entry | its own | its own |

One adapter per app (T16).
Each adapter's flags and output are pinned by fixture tests in `crates/sy-service/fixtures/bridge/`.
A vendor's change breaks one adapter's test, not the bridge.
The flags were checked against Claude Code 2.1.311 and Codex CLI 0.154.0.

## Accounts (LS9)

An account is one app signed in one way.
Its id is `<app>@<name>`, like `claude-code@personal`.
It names one of these, or neither:

- **A sign-in folder.** The app keeps its own login there. An account named like an install in `instances.toml` (Stage 4, D204) takes that install's folder.
- **An identity.** The access process holds its key. The agent starts through `sy run`, which asks the access process and places the key in the agent's own environment only.

With neither, the app uses its usual sign-in.

The rules that keep it safe:

- **No key in an account.** A field that looks like a key, or holds a `sy://` reference, is refused. An unknown field (such as `token`) is refused.
- **No key from the service.** The agent starts with a clean environment: only where things are (`HOME`, `PATH`, `LANG` and the like), never what anything signs in with. A key in the service's own environment never reaches it.
- **One account, one sign-in.** Two accounts of one app on the same folder and identity are refused.
- **Ollama and MCP clients take no identity.** The bridge would have to hold the key.

Accounts live in the service's data folder (`bridge/accounts.json`), never in git, because an identity's name can name an employer.

## What a run gets

- **Synapse's tools and nothing else.** Its only MCP server is `sy-service --mcp <workspace>` ([mcp-tools.md](mcp-tools.md)), named `sy`. On Linux and macOS the server starts with a clean environment of its own (`/usr/bin/env -i`), so the agent's key never reaches it.
- **No shell and no file edits.** Claude Code gets no built-in tools (`--tools ""`). Codex runs with a read-only sandbox. Every write is a proposal through the tools.
- **An empty folder of its own** to run in (`bridge/runs/<id>/work`). No workspace file is loaded as instructions.
- **The chat's context.** A prompt is the preamble, the packed context, then the person's words. The packer is L1.3's `pack::Context`: the item and its directions within a token budget, fenced as data ([chat-context.md](chat-context.md)). `Bridge::start_packed` takes context already packed, for a caller that packs its own: "Gather what I already know" packs its numbered sources ([gather.md](gather.md)).

A run's record is kept in `bridge/runs/<id>/run.json`.
Its events carry tool names only, never their arguments.

## The local API

The app calls these through its allow-list (`app/src-tauri/src/lib.rs`).
The generated types are `BridgeAccount`, `BridgeKind`, `BridgeScope`, `BridgeRun`, `BridgeRunState` and `BridgeEvent`.

| Method | What it does |
|---|---|
| `bridge_agents` | The apps, whether each is on this machine, and the accounts |
| `bridge_connect {account}` | Adds or replaces an account, after the checks above |
| `bridge_disconnect {id}` | Removes an account |
| `bridge_check {id}` | What a run starts, with references only, and the app's version |
| `bridge_entry` | The server entry for any MCP client |
| `bridge_start {id, prompt, scope?}` | Starts a run; `scope` is `{item, label}` |
| `bridge_run {id}` | One run as it stands, with its events |
| `bridge_runs` | Every run this service started |
| `bridge_stop {id}` | Stops a run |

The app follows a run by asking `bridge_run`; no event is pushed yet.

## An Agent SDK script

The bridge runs your `command` with the prompt on standard input.
It sets `SY_MCP_CONFIG` (the MCP config file), `SY_ALLOWED_TOOLS` (`mcp__sy`) and, when the account names one, `SY_MODEL`.
The script passes them to the SDK's `query()` and prints each message as one JSON line.

## The test (LS9)

For Claude Code, the Agent SDK and Codex, a fake `sy run` places a canary token.
A fake agent records what it got.
The agent gets the canary, on its own account, and none of the keys planted in the service's environment.
Then every file the bridge keeps and every view it shows are searched: none holds the canary or a planted key.
For Ollama, the requests carry no credential header and no planted key.
The tests are `bridge::tests::ls9_*` and `ollama_runs_synapses_tools_and_sends_no_credential`.

## Not yet

- **The screens.** Connect an agent app (SY-91) and Settings (SY-90) are app items to come; the engine and API are ready for them.
- **A destructive tool in an Ollama run** is refused, as in `sy-service --mcp`. L1.6 gives it the in-app ask.
- **Keeping the server entry in each app's own config.** The keeper (D197) still places `sy-health`. Whether `sy-service --mcp` replaces it there is a decision for later ([mcp-tools.md](mcp-tools.md), "The older servers").
- **Windows.** The tools server there starts with the agent's environment, and the LS9 tests run on Linux and macOS only.
