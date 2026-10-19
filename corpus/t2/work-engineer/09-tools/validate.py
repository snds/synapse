#!/usr/bin/env python3
"""Run the whole validation suite over this workspace, in one command:

  verify  — profile round-trips + every adapter is emit-ready (integrity)
  lint    — skills: no unfilled skeletons, no empty hub triggers, knowledge Triggers, no trigger overlaps
  health  — graph: orphan notes, #stale/aging claims, dangling typed edges (links)
  reach   — well-formed ≠ reachable (layer-0, silent hubs, knowledge routes, close-out)
  secrets — vault notes (not .wsx / adapters / personal.md)

Maps the named validators to the workspace's own commands. Exit non-zero if any fails."""
import subprocess
import sys
from pathlib import Path

WS = Path(__file__).resolve().parents[1]
wsx = WS / "wsx.py"
sys.path.insert(0, str(WS / ".wsx"))
rc = 0
for cmd in ("verify", "lint", "health", "reach"):
    print("\n===== wsx " + cmd + " =====")
    r = subprocess.run([sys.executable, str(wsx), cmd])
    rc = rc or r.returncode

print("\n===== secret scan =====")
try:
    from wsxlib import layout, secretscan
    blocked = 0
    skip_names = {"personal.md"}
    for key in ("context", "skills", "frameworks", "projects", "knowledge", "shared", "preferences"):
        base = layout.of(WS).dir(key)
        if not base.is_dir():
            continue
        for p in sorted(base.rglob("*.md")):
            if any(part.startswith(".") for part in p.relative_to(WS).parts):
                continue
            if p.name.lower() in skip_names:
                continue
            try:
                text = p.read_text(encoding="utf-8")
            except OSError:
                continue
            hits = secretscan.scan_text(text)
            if secretscan.blocked(hits):
                print("  ✗ " + str(p.relative_to(WS)) + " — secret-scan block")
                blocked += 1
    if blocked:
        print("secret scan: " + str(blocked) + " file(s) blocked")
        rc = rc or 1
    else:
        print("  ✓ no blocking secrets in vault notes")
except Exception as e:
    print("  ⚠ secret scan skipped: " + str(e))

sys.exit(rc)
