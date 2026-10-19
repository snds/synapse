#!/usr/bin/env python3
"""Rebuild <skills>/skills.registry.json from every skill's front matter.

Run from anywhere: `python3 09-tools/build-registry.py`. The registry is the machine
index the trigger-router hook reads; a skill routes on the triggers IT declares — there is
no hardcoded routing table. Uses the workspace's own copied-in library (.wsx/)."""
import sys
from pathlib import Path

WS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(WS / ".wsx"))
try:
    from wsxlib import registry
except Exception:
    sys.stderr.write("This tool needs the copied-in CLI (.wsx/). Run `python3 wsx.py upgrade` first.\n")
    sys.exit(1)

out = registry.build(WS)
print("wrote", out.relative_to(WS))
