# Wiring agent apps: `sy setup <app>` and `sy prime`

`sy setup <app> <workspace>` wires one agent app to Synapse.
After that, every session in the app registers with the hub and sees its notices when it starts.
This is Stage L item L5.2 ([plan 18 §6.2](../plan/18-workspace-layers.md#62-how-it-works), §3.3; D239, D240, D266).

## What setup does

- **Hooks**, where the app has them. Synapse merges its entries into the app's own hooks file:
  - the session-start hook runs `sy prime <app> <workspace> --hook`;
  - the other hooks run `sy sessions hook <event> --surface <app>`.
- **The rules block.** The Surface installer's marked block, pointing the app at the workspace (Stage 3).
- **It reports two more things:**
  - the MCP entry `sy-health`, which `sy access surfaces --workspace <workspace> --apply` places;
  - the contract section in `AGENTS.md`, which `sy contract plan <workspace>` proposes.

Without `--apply`, setup only shows the plan.
`--apply` writes it, and only from a person's own terminal.
An agent's shell is refused, as for the MCP entries.

## The three apps with a connector

| App | Hooks file | Events | Coordination |
|---|---|---|---|
| Claude Code | `~/.claude/settings.json` | SessionStart, UserPromptSubmit, PreToolUse (edits), Stop, SessionEnd | Enforced: a pause blocks the write |
| Codex | `~/.codex/hooks.json` | SessionStart, UserPromptSubmit, Stop | Advised |
| Cursor | `~/.cursor/hooks.json` | sessionStart, beforeSubmitPrompt, stop | Advised |

- Advised (D266) means Synapse warns about a collision, and the git pre-commit hook is the hard stop. `sy setup git <repo>` places it ([scoring.md](scoring.md), L5.6).
- Codex edits files through `apply_patch`, which its PreToolUse doesn't cover, so it is advised.
- Claude Code's format is checked on a device. Codex's and Cursor's follow the vendors' docs and still need a check on a device.
- Every other app is advised: it gets its rules block and MCP entry, and runs `sy prime` itself when its rules say so. Detecting and wiring every app at once is L6.1: [detect-and-wire.md](detect-and-wire.md).

The table lives in code as `sy_surface::connect::DIALECTS`.

## Writing and undoing

- Entries are merged in as text (`sy_surface::json_text`). Every other byte of the file stays as the app wrote it.
- A file with comments or trailing commas isn't plain JSON. It is left alone, and the plan says so.
- Synapse's entries are known by what they run: a program named `sy` with `prime` or `sessions hook`.
- Each write has an install record (`merged-entry`, content `hooks`) and a backup of the file.
- `sy setup <app> <workspace> --uninstall` takes the hooks out:
  - while the file is as Synapse left it, it goes back byte for byte;
  - once the app has changed it, only Synapse's entries come out;
  - a file Synapse made that holds nothing else is removed.
- `sy uninstall` undoes the hooks with everything else, from the same records.

## `sy prime`

What a session hears at start:

1. It registers the session with the hub, and names the other live sessions in the same repository.
2. It prints the notice block for the session's project and app, without the notices already seen.
3. It marks the notices it showed as seen, in the hub.

- The project is `--project`, else the folder name of the project the working folder belongs to.
- `--hook` reads the app's hook input on stdin and answers in the app's terms. Cursor gets JSON.
- The contract section isn't printed: it is already in `AGENTS.md`.
- It always exits 0 (LS11). Without the hub, or with records that don't read, it prints one short line and the session goes on.

## The seen marks

- They are the hub's live state, a table in `hub.sqlite` (`sy_hub::seen`), not a workspace write.
- A notice clears on this machine once a session in its scope has been shown it.
- If a mark can't be saved, the notice shows again next time. Nothing stops.
- Syncing the marks between devices comes with the event stream and the transport (L5.8, L5.9).

## What the SY-91 screen needs from here

- `sy setup <app> <workspace> --json` gives: the app, enforced or advised, whether its hook format is checked, the events, each planned write with its text, what is skipped and why, the MCP entry's state, the contract section's state, and the session-start command.
- Apply and uninstall are a person's action. The service will call the same `sy_surface::connect::plan` and `sy_surface::install::apply`, as Settings → Agent apps already does for the rules block.
- `sy_surface::install::reach` reports whether the hooks are still in place.
