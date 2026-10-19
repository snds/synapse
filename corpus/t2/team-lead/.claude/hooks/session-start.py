#!/usr/bin/env python3
"""SessionStart hook — inject this workspace's hot context at the top of every session.

WHAT IT DOES: reads a few local markdown files and prints them, so the assistant starts
with your critical facts and current work instead of a cold context.

WHAT IT DOES NOT DO: it makes no network calls, writes nothing, runs nothing else, and
NEVER reads `06-context/personal.md` (the walled private note). It is read-only and local.
Delete `.claude/settings.json` (or this file) to turn it off.

Token-frugal on purpose: the hot cache in full, then only the HEAD of the growing logs.
"""
import sys
from pathlib import Path

WS = Path(__file__).resolve().parents[2]
HEAD_LINES = 40          # never dump a whole growing log


def head(rel, n=HEAD_LINES, whole=False):
    f = WS / rel
    if not f.exists():
        return ""
    try:
        text = f.read_text(encoding="utf-8")
    except OSError:
        return ""
    if whole:
        return text.strip()
    lines = text.splitlines()
    out = "\n".join(lines[:n]).strip()
    if len(lines) > n:
        out += f"\n\n_…(head only — open `{rel}` for the rest)_"
    return out


def main():
    parts = ["# Workspace context (auto-loaded)", ""]
    crit = head("06-context/CRITICAL_FACTS.md", whole=True)
    if crit:
        parts += ["## Critical facts — never re-derive these", "", crit, ""]
    proj = head("06-context/project-context.md")
    if proj:
        parts += ["## Current work (head of project-context.md)", "", proj, ""]
    log = head("06-context/session-log.md", n=25)
    if log:
        parts += ["## Recent sessions (head)", "", log, ""]
    parts += [
        "## Standing rules",
        "- **"workspace" / "second brain" / "micro-brain" / "my notes" = THIS vault.** Resolve those",
        "  words here first; don't assume a commercial connector (Notion/Confluence/Drive/Slack/…) unless named.",
        "- Read frugally: heads of logs, not whole files. Load a skill only when its trigger fires.",
        "- Privacy wall: never read `06-context/personal.md` unless explicitly asked.",
        "- Start any browse from `HOME.md`. Adapters (`AGENTS.md`, `CLAUDE.md`, `_INDEX.md`)",
        "  are GENERATED — edit the canonical source and re-run `wsx emit`.",
        "- Record a real choice as an ADR in `06-context/decisions/`; a durable insight in `08-knowledge/`.",
        "",
    ]
    sys.stdout.write("\n".join(parts))
    return 0


if __name__ == "__main__":
    sys.exit(main())
