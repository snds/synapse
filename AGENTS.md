# AGENTS.md — Synapse

For every agent working in this repo (Codex, Cursor, Gemini, Claude and others). Project overview and conduct: [README.md](README.md).

## Floorplan: a map of this codebase

`floorplan/` holds a map of the code: every module and file with a plain-language name and a one-line description, and what connects to what. For questions like "where is X", "how does Y work" or "what uses Z", look it up before searching the code. Run these from the repo root (needs Node only, no agent):

- `node floorplan/query.mjs find "<words>"`: modules and files that match
- `node floorplan/query.mjs show <file path | module id>`: what it is, what it uses, what uses it
- `node floorplan/query.mjs path <from> <to>`: how two things connect
- `node floorplan/query.mjs overview`: the whole system at a glance

Notes:

- **Local to the machine that built it.** `floorplan/` ignores itself in git. If the folder is missing (a cloud session, another device), skip this and read the code; a Claude Code session with the floorplan plugin can build it.
- **It can lag behind recent edits.** Confirm in the code before changing anything.
- **To see it:** `node floorplan/serve.mjs` serves the visual map at http://127.0.0.1:4378.
- **To update it:** ask for "update the floorplan" (Claude Code's `/floorplan:floorplan`, Codex's `$floorplan`); only changed files are re-read. The hand-written parts are `floorplan/architecture.json` and `floorplan/descriptions/`.

Project intent: PROJECT.md (problem, audience, knowns/unknowns, scope).
