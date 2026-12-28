# AGENTS.md — {{whose}}

This folder is {{whose}}: notes, skills, projects and what's been learned, in plain files, for any AI agent to work from. {{meaning}} Any agent can follow this file by reading it; nothing here needs a particular app.

## Read first, every session

1. `06-context/CRITICAL_FACTS.md`: the few facts that matter every time.
2. The project you're working on: its `07-projects/<project>/SESSION-STATE.md`, the **Live handoff** block first. It says where the last session stopped and what's next.
3. The top of `06-context/session-log.md` only, never the whole file.
4. `04-preferences/user-preferences.md`: how {{first}} wants to be spoken to. Follow it in every reply.

## Finding the right skill

Each skill is a folder in `03-skills/` with a `SKILL.md`. Its `metadata.triggers` say which requests it's for. Load a skill only when one of its triggers is in the request; load its hub first (`metadata.hub`), then the skill. Never read every skill, or `03-skills/skills.registry.json` whole. Some skills have a note in `04-preferences/skills/<skill>.md`: how that skill should work here. Read it right after the skill; where the two differ, follow the note.

If the `sy` command is installed, `sy route . "<the request>"` lists the skills to load, in order. For a chat that can't read files, paste `.agents/context-pack.md` instead.

## Writing here

- **Archive, don't delete.** Move what's retired to `_archive/`, saying why.
- **Batons stay current.** Before you stop, rewrite the project's Live handoff: focus, last action, next action, open decisions. Keep a baton under 12 KB; move older history to `history/YYYY-MM.md` beside it, word for word.
- **One home per fact.** A fact lives in one file; others link to it.
- **Knowledge** (`08-knowledge/`) is what's been learned and stays true; **memory** (`06-context/memory/`) is one durable fact per file; **decisions** (`06-context/decisions/`) say why a choice was made.
- **New skills** follow `01-frameworks/skill-authoring.md`.

## Before you say it's done

Check the work against what was asked, then run the workspace's checks (`sy check .` when `sy` is installed) and fix what they find. Say plainly what you checked and what you didn't.

## Walls

{{walls}}

## Plain language

Answer first. One idea per sentence. Ordinary words; explain a term the first time you use it. Keep the depth.
