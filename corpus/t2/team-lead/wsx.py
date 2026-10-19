#!/usr/bin/env python3
"""wsx — run this workspace's own copy of the CLI.

    python3 wsx.py doctor        # where am I, what should I run next
    python3 wsx.py health        # graph hygiene: orphans, stale claims, dangling edges
    python3 wsx.py emit all      # recompile the AI adapter files
    python3 wsx.py upgrade       # non-destructive corrective pass
    python3 wsx.py sync          # commit + push

This launcher and `.wsx/` are self-contained copies, so the workspace is self-sufficient:
no install, no PATH, and it keeps working on every machine you sync it to. Refresh the
this copy any time with `wsx upgrade` from a newer generator.
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / ".wsx"))

from wsxlib.cli import main  # noqa: E402

if __name__ == "__main__":
    sys.exit(main())
