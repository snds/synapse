# Log watching

The hub sees sessions in agent apps that have no hooks by looking at the session logs those apps keep on this machine.
It keeps who the session is, where it works and when it was active.
It never keeps a prompt, a reply or any other text from a log.
This is Stage L item L5.3 ([plan 18 §6.2](../plan/18-workspace-layers.md#62-how-it-works), threat T5; [security review](../stage-l/security-review.md) LS8).
The code is `sy_hub::logwatch`.

## What it reads

| App | Where | What it takes |
|---|---|---|
| Claude Code | `~/.claude/projects/<folder>/<session>.jsonl` (or `$CLAUDE_CONFIG_DIR/projects`) | The session id from the file name; `cwd` and the first `timestamp` from the first lines |
| Codex | `~/.codex/sessions/YYYY/MM/DD/rollout-…jsonl` (or `$CODEX_HOME/sessions`) | `id`, `cwd` and `timestamp` from the first line, `session_meta` |
| Cursor | its `workspaceStorage` folder (`~/Library/Application Support/Cursor/User/…` on a Mac) | The folder from `workspace.json`; the time `state.vscdb` was last written. The database itself, which holds the chats, is never opened |

Each one becomes a session in the hub's registry.
Claude Code and Codex sessions get the id their hook uses, `cc-<id>` and `cx-<id>`, so a session seen by its hook and by its log is one session.
A Cursor folder gets `cursor-<folder hash>`: Cursor's files name no chat, so it can't match the hook's `cu-<chat>`.
The repository, worktree and branch come from git, not from the log.

## How it keeps prompts out

- **Only fresh logs are opened.** A log not written in the last 10 minutes is judged by its time and never opened.
- **Only the head is read:** at most 50 lines and 4 MB.
- **Each line is read into a type with only the allowed fields.** The parser skips everything else.
- **What is kept is checked.** An id is letters, digits and dashes, up to 64. A path must be absolute and be a folder on this machine. A time must parse. Anything else drops the log.
- **Links are not followed.** A log that is a link is skipped.
- **Local only.** It reads this machine's files and sends nothing. What reaches the hub is the same record a hook makes.

The test `a_canary_prompt_line_never_appears_in_the_hubs_state` plants a canary in every prompt, reply, summary, tool result and stray field of fixture logs for all three apps, and in a path and an id.
It then searches the SQLite file, the settings file, the ledger's history and the reported results. The canary is never there.

## When it runs

- The tray service looks once a minute.
- `sy sessions watch` looks once and says what it did: `begun`, `renewed`, `unchanged` or `skipped`.

A session the logs show is begun, or renewed when its log was written after its last heartbeat.
A session that ended is begun again only when its log was written after it ended.
The watcher never ends a session. The registry's timers let a silent one go quiet, then lost.

## Switching it off

Every app is on until switched off.

```
sy sessions watch off cursor
sy sessions watch on cursor
```

The setting is `logwatch.json` in the hub's folder, beside `hub.sqlite`.
If that file can't be read, every app counts as off, so a damaged file never widens what is read.

## Not covered yet

- **Other apps.** Gemini CLI names its folders by a hash of the project path, so its logs don't say where a session works. Windsurf, Copilot and the rest keep no session log the watcher can use. They join through hooks (`sy setup`, L5.2) or not at all.
- **Cursor's presence is rough.** `state.vscdb` changes whenever a Cursor window works in a folder, not only when its agent does. Cursor's own hooks (L5.2) are the precise signal.
- **The formats are the vendors'.** Each has a fixture under `crates/sy-hub/fixtures/logwatch/`. A format change makes that app's sessions stop appearing; it can't make text leak, because only the allowed fields are ever read.
