#!/usr/bin/env python3
"""Stage 2 item 13: `sy surfaces` against scripts/surface-probe.py on this computer.

Both read the same catalog and look at the same places. This compares, app by app, whether it
was detected, each detection rule's answer, and each user or managed read location's existence,
size or entry count and size-limit flag.

Usage: python3 scripts/surface-parity.py <sy-binary>
Prints counts only: which apps are installed is a machine detail. Exits 1 when anything differs.
"""
import json
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent


def main(sy):
    with tempfile.TemporaryDirectory() as out:
        run = subprocess.run([sys.executable, str(REPO / "scripts" / "surface-probe.py"), "--out", out],
                             capture_output=True, text=True)
        if run.returncode:
            sys.exit(run.stderr)
        py = json.loads(next(Path(out).glob("surface-probe-*.json")).read_text())["results"]
    rs = json.loads(subprocess.run([sy, "surfaces", "--json"], capture_output=True, text=True, check=True).stdout)
    py = {r["id"]: r for r in py}
    rs = {r["id"]: r for r in rs}
    diffs = 0
    checked = {"apps": 0, "rules": 0, "locations": 0}
    for sid, p in py.items():
        r = rs.get(sid)
        checked["apps"] += 1
        if not r or p["detected"] != r["detected"]:
            diffs += 1
            print(f"  differs: {sid} detected")
            continue
        for pd, rd in zip(p["detect"], r["detect"], strict=True):
            checked["rules"] += 1
            found = pd["found"]
            if found != rd["found"] or pd.get("version") != rd.get("version") or pd.get("hosts", []) != rd.get("hosts", []):
                diffs += 1
                print(f"  differs: {sid} rule {rd['kind']}")
        locs = [l for l in p["locations"] if l["level"] != "project"]
        for pl, rl in zip(locs, r["locations"], strict=True):
            checked["locations"] += 1
            same = (pl["exists"] == rl["exists"] and pl.get("bytes") == rl["bytes"]
                    and pl.get("entries") == rl["entries"] and pl.get("over_limit", False) == rl["over_limit"])
            if not same:
                diffs += 1
                print(f"  differs: {sid} location {rl['level']}")
    detected = sum(r["detected"] for r in rs.values())
    print(f"{checked['apps']} apps ({detected} detected), {checked['rules']} detection rules, "
          f"{checked['locations']} locations compared: {diffs} differ")
    return 1 if diffs else 0


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    sys.exit(main(sys.argv[1]))
