#!/usr/bin/env python3
"""SessionEnd hook — audit that this session got recorded before it ends.

Checks for a session fragment under <context>/sessions/ dated today. If none exists, it
reminds you to run the close-out (write a fragment, then `wsx compact` + `wsx sync`) so the
work is saved and folded into the log. Read-only, local, never blocks. Neutral — no
hardcoded identity; it detects the workspace layout (numbered or flat) at runtime.
"""
import sys
from datetime import datetime, timezone
from pathlib import Path

WS = Path(__file__).resolve().parents[2]


def _dir(logical):
    _NUM = {"context": "06-context"}
    num = _NUM.get(logical, logical)
    if (WS / num).is_dir():
        return num
    if (WS / logical).is_dir():
        return logical
    return num


def main():
    ctx = _dir("context")
    frag_dir = WS / ctx / "sessions"
    today = datetime.now(timezone.utc).astimezone().strftime("%Y-%m-%d")
    if frag_dir.is_dir() and any(today in p.name for p in frag_dir.glob("*.md")):
        return 0  # a fragment for today exists — the session was recorded
    sys.stdout.write(
        "# Session audit\n\n"
        "No session fragment was recorded today. Before finishing, write your Session\n"
        f"Block to `{ctx}/sessions/<date>-<id>.md` (with a `SessionID:` line), then run\n"
        "`wsx compact` and `wsx sync` so the work is saved and folded into the log.\n"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
