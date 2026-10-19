#!/usr/bin/env python3
"""Weave a generated `## Related` block into each skill from the hub graph.

Run: `python3 09-tools/build-related.py`. Marker-delimited and idempotent — it only ever
rewrites its own block, never your hand-authored body. Uses the copied-in library (.wsx/)."""
import sys
from pathlib import Path

WS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(WS / ".wsx"))
try:
    from wsxlib import related
except Exception:
    sys.stderr.write("This tool needs the copied-in CLI (.wsx/). Run `python3 wsx.py upgrade` first.\n")
    sys.exit(1)

sys.exit(related.run(WS))
