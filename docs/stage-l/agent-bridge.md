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
| Cursor CLI | `agent -p --output-format stream-json` (the program was `cursor-agent`; both names are looked for) | its usual sign-in only: where Cursor keeps it isn't documented | `CURSOR_API_KEY` |
| Gemini CLI | `gemini --output-format stream-json`, the prompt on stdin | the folder that holds its `.gemini` (`GEMINI_CLI_HOME`) | `GEMINI_API_KEY` |
| Copilot CLI | `copilot -p <prompt> --output-format json` | its folder (`COPILOT_HOME`); the token itself is in the system keychain | `COPILOT_GITHUB_TOKEN` |
| Ollama | the bridge talks to it over `/api/chat` and runs the tools itself | none: it runs on this machine | none |
| Any MCP client | on its own; the bridge gives it the server entry | its own | its own |

One adapter per app (T16).
Each adapter's flags and output are pinned by fixture tests in `crates/sy-service/fixtures/bridge/`.
A vendor's change breaks one adapter's test, not the bridge.
The flags were checked against Claude Code 2.1.311 and Codex CLI 0.154.0.
Cursor's, Gemini's and Copilot's were checked against each vendor's documentation on 2026-11-21, not a real run: none of the three was installed where they were built.
Their fixtures follow the documented output; Copilot's JSON events aren't documented at all, so its fixture follows its changelog and published parsers.
Capture a real run of each and pin its fixture to it before relying on it.

## Connecting through the app's own sign-in (D274, L6.13)

Each app that writes suggestions connects through its own sign-in, in the same four steps (designs SY-96 to SY-99 and SY-105):

1. **Sign in.** What you sign in with, where, the command that runs, and where answers go. Nothing runs yet.
2. **Finish in the browser.** The app's own sign-in command runs on this machine: `claude auth login`, `codex login`, `agent login`. The bridge reads its output only for the link to show, and asks the app's status command every two seconds (`claude auth status`, `codex login status`, `agent status`). Copilot CLI shows a one-time code instead (`copilot login --device-code`), and has no status command: it is signed in when that command ends well. Gemini CLI has no sign-in command a program can run: the person runs `gemini` once in a terminal and chooses Sign in with Google, and the bridge waits for `.gemini/oauth_creds.json` to appear (it never reads the file).
3. **Check.** Signed in; runs without a window; writes a test suggestion. The test is a real headless run of the bridge, in an empty folder of its own, so a connection that can't write is never shown as connected.
4. **Connected.** Only now is the account saved in `accounts.json`, with who the app says it is signed in as (an email or a plan's name; never a key).

An app that isn't on this machine shows its install command (SY-106); Synapse installs nothing.
Anything that goes wrong shows why, and nothing is saved (SY-107). Try again runs the sign-in again.
The sign-in and status commands get the same clean environment as a run, plus what a browser needs to open (`DISPLAY` and the like); they never get a key from the service.
The code is `bridge::signin`; its tests are `bridge::signin::tests`.

**Who writes suggestions** (D273 §3, widened by D274 §1): the local writing model when it is chosen and ready; else the first connected app in this order: Claude Code (on Haiku), Codex, Cursor CLI, Gemini CLI, Copilot CLI, then the Agent SDK and Ollama; else matching only. `signin::writers` and `signin::choose` give the order and the choice; the caller says whether the local model is ready.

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
The generated types are `BridgeAccount`, `BridgeKind`, `BridgeScope`, `BridgeRun`, `BridgeRunState`, `BridgeEvent`, `BridgeWriter`, `WriterChoice`, and the sign-in's `SigninFlow`, `SigninStep`, `SigninFacts`, `SigninMark` and `SigninMethod`.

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
| `bridge_signin_apps` | The apps that sign in, whether each is here, and their accounts |
| `bridge_signin_begin {kind, name?, folder?, program?}` | Step 1 (or not installed): a new sign-in for `<kind>@<name>` |
| `bridge_signin_open {flow}` | Step 2: runs the app's sign-in; also Try again and Check again |
| `bridge_signin_state {flow}` | Where it stands; each ask moves it on (the app asks once a second) |
| `bridge_signin_cancel {flow}` | Stops it; nothing is saved |
| `bridge_writers {local_ready?}` | The connected apps that can write, in order, and who writes now |

The app follows a run by asking `bridge_run`; no event is pushed yet.

## An Agent SDK script

The bridge runs your `command` with the prompt on standard input.
It sets `SY_MCP_CONFIG` (the MCP config file), `SY_ALLOWED_TOOLS` (`mcp__sy`) and, when the account names one, `SY_MODEL`.
The script passes them to the SDK's `query()` and prints each message as one JSON line.

## The test (LS9)

For Claude Code, the Agent SDK, Codex, Cursor CLI, Gemini CLI and Copilot CLI, a fake `sy run` places a canary token.
A fake agent records what it got.
The agent gets the canary, on its own account, and none of the keys planted in the service's environment.
Then every file the bridge keeps and every view it shows are searched: none holds the canary or a planted key.
For Ollama, the requests carry no credential header and no planted key.
The tests are `bridge::tests::ls9_*` and `ollama_runs_synapses_tools_and_sends_no_credential`.

## Not yet

- **The other screens.** Connect an agent app (SY-91) is an app item to come. The sign-in dialog is built and opens from Settings › Connections › Agent sign-ins and from Sign in on the first-run agents step; the agents-up-front step (SY-93, SY-94) is L6.12's.
- **Real runs of Cursor CLI, Gemini CLI and Copilot CLI** to pin their fixtures (see above).
- **A destructive tool in an Ollama run** is refused, as in `sy-service --mcp`. L1.6 gives it the in-app ask.
- **Keeping the server entry in each app's own config.** The keeper (D197) still places `sy-health`. Whether `sy-service --mcp` replaces it there is a decision for later ([mcp-tools.md](mcp-tools.md), "The older servers").
- **Windows.** The tools server there starts with the agent's environment, and the LS9 tests run on Linux and macOS only.
