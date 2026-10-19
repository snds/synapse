---
name: workspace-maintenance
description: >-
  Repair, update, or health-check THIS workspace. Use whenever the person says
  "update my workspace", "upgrade my workspace", "fix my workspace", "something's
  wrong with my workspace", "check my workspace", "is my workspace set up right",
  or reports that files/links/settings look stale or contradictory. Drives the
  workspace's own copy of the `wsx` CLI — the person never needs a command line.
triggers:
  - update my workspace
  - upgrade my workspace
  - fix my workspace
  - check my workspace
  - workspace health
  - something is wrong with my workspace
---

# Workspace maintenance — you drive the tools, not the person

This workspace ships its own copy of the CLI at `wsx.py` (under `.wsx/`), so everything
below runs **here**, with no install and no PATH setup. **Run these yourself** — the
person should never be asked to open a terminal or paste a command.

## The repair pass (run in this order)

```bash
python3 wsx.py diagnose          # REPORT everything wrong/stale in this workspace, each with a fix
python3 wsx.py diagnose --fix    # apply the SAFE, non-destructive corrections (upgrade+emit+reindex)
python3 wsx.py doctor            # environment: python, git, git identity
python3 wsx.py health            # orphan notes, #stale/aging claims, dangling typed edges
python3 wsx.py lint              # skills: unfilled skeletons, trigger overlaps
```

Start with **`diagnose`** — it's the one-shot readout for an existing workspace (layout,
scaffold, graph, integrity, adapters, git, self-sufficiency). `diagnose --fix` applies only
what's safe and leaves anything needing judgment (a dangling link, a migration, a missing
remote) clearly flagged for you to handle. `upgrade` (which `--fix` runs) is **non-destructive**
— it never overwrites anything the person wrote. It adds
missing scaffold, regenerates the derived layer (HOME, indexes, `06-context/profile.md`),
repairs known-stale generated lines, and lands a first git commit if the repo has none.

## Then interpret the output for them, in plain language

Report **what changed and what it means**, not raw tool output. Specifically:

- **`doctor` or `upgrade` says git identity is not set** → this is why nothing is being
  saved to history. Ask them: *"What name and email should your saved work be signed
  with?"* then run it **for them**:
  `python3 wsx.py identity --name "…" --email "…"`
  That sets it for this workspace only (not their global git config) and makes the first
  commit. If they don't want a personal address in public commits, suggest their GitHub
  noreply address (Settings → Emails → *Keep my email private*).
- **`health` lists orphan notes** → offer to link each from its natural parent, or archive
  it. Never delete.
- **`health`/`lint` flag stale or unfinished content** → offer to fix; get a yes first.
- **No git remote yet** → `python3 wsx.py remote` explains the free options; they create the
  empty repo, you wire it with `python3 wsx.py remote <url>` then `python3 wsx.py sync`.

## Make every session auto-orient (cross-window, so they never have to nudge you)

By default a NEW window that isn't already inside this folder starts cold — the vault's own
`CLAUDE.md` only loads once you're working inside it. The fix is a one-time pointer in each
tool's GLOBAL config (e.g. `~/.claude/CLAUDE.md`), which loads on every session everywhere:

```bash
python3 wsx.py bridge list             # which AI tools are installed + their status
python3 wsx.py bridge point            # write the workspace pointer into each tool's global config
```

`bridge point` is idempotent and append-only (marker-delimited — it never clobbers their own
global rules). After it runs, any Claude Code / Codex / Gemini session — even outside this
folder — orients from the vault on its own (reads `CRITICAL_FACTS.md`, skims the logs, respects
the privacy wall). Offer this whenever the person says they have to remind you to look at their
workspace / second brain each time. (Cursor/ChatGPT/claude.ai have no global file — `bridge list`
shows which are `manual`; for those, guide them per `bridge point`'s notes.)

## Ground rules

- Never ask the person to run a command. You have the tools; use them.
- Never read `06-context/personal.md` unless they explicitly ask.
- The canonical source is `06-context/` + `03-skills/`; files under `adapters/`, `AGENTS.md`,
  `CLAUDE.md`, `HOME.md`, and the `_INDEX.md` files are **generated** — fix the source and
  re-run `emit`, never hand-edit the output.
