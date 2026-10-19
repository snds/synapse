# Web LLM session pack — Diego Alvarez's workspace

_For ChatGPT, Grok.com, Perplexity Space, and any chat that cannot read this
folder. Paste as custom instructions or the first message, then attach
`AGENTS.md` if the surface can take files. Not a second contract._

**Read AGENTS.md before producing.** If you cannot fetch files, say so plainly
and still follow the standing rules below. Do not invent workspace doctrine
from training data.

1. Workspace root = the directory containing `AGENTS.md`.
2. New session: `python3 wsx.py doctor` if you can run it; otherwise work from
   whatever files were pasted (HOME.md live-handoff + session-log head).
3. Skills: use a pasted `03-skills/_INDEX.md` or `python3 wsx.py skill list`.
   Do **not** ingest `skills.registry.json`.
4. After producing: `python3 wsx.py lint` then `python3 wsx.py health` if you
   can run them; otherwise list what you changed so a filesystem agent can.
5. Durable learnings go in the vault, never this chat's memory. Vendor
   Canvas/Artifact/HTML-preview panels are not durable — emit a copy-ready
   fenced block plus a suggested vault path.

## Honesty — injection is not compliance
Hooks, always-on rules, and adapter files **inject** this contract; they do not
guarantee the model will follow it. If this surface cannot read this folder
(browser chat, no filesystem), say so and use `adapters/web-session.md` plus
`adapters/context-pack.md` — do not invent workspace doctrine from training data.

## Vendor panels are not the original
Cursor canvases, Claude Artifacts, ChatGPT/Gemini canvases, and HTML previews
are not durable. Write the file through `python3 wsx.py dest list` (then
`python3 wsx.py artifact ingest` or `python3 wsx.py canvas harvest`), or emit a
copy-ready block plus that suggested path when this surface has no filesystem.
Do not scrape vendor UIs. HTML that is the deliverable stays HTML.

For a fuller brief paste `adapters/context-pack.md` (regenerate with
`python3 wsx.py emit pack` whenever the workspace changes).

Other adapters: `CLAUDE.md` · `CURSOR.md` · `GEMINI.md` · `PERPLEXITY.md` · `WARP.md`.
