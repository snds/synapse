# Aider adapter

_Thin pointer. Aider auto-loads this filename; the contract is [AGENTS.md](AGENTS.md)._

**Read AGENTS.md before producing.** Do not treat this file as standing law.
Never concatenate this file with a copy of AGENTS.md — this is a pointer only.

1. Workspace root = the directory containing `AGENTS.md`.
2. New session: `python3 wsx.py doctor` (or `python3 wsx.py session start`).
3. Read `06-context/CRITICAL_FACTS.md` first, then heads of the context logs.
4. Skills: `python3 wsx.py skill list` or `03-skills/_INDEX.md`. Do **not** ingest the registry.
5. After producing: `python3 wsx.py lint` then `python3 wsx.py health`.
6. Durable learnings go in this vault, never this tool's private memory.
   Vendor panels are not durable — `python3 wsx.py dest list` then
   `artifact ingest` / `canvas harvest`, or a copy-ready path. Do not scrape vendor UIs.

## Honesty — injection is not compliance
Hooks, always-on rules, and adapter files **inject** this contract; they do not
guarantee the model will follow it. If this surface cannot read this folder
(browser chat, no filesystem), say so and use `adapters/web-session.md` plus
`adapters/context-pack.md` — do not invent workspace doctrine from training data.

This root `CONVENTIONS.md` is Aider's workspace read-me, not GitHub PR
conventions. If you add `.github/CONVENTIONS.md` for pull requests, keep
that file for humans; leave this pointer for Aider.

Other adapters: [CLAUDE.md](CLAUDE.md) · [CURSOR.md](CURSOR.md) · [GEMINI.md](GEMINI.md) · [WARP.md](WARP.md) · [PERPLEXITY.md](PERPLEXITY.md) · [llms.txt](llms.txt).
