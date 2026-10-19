#!/usr/bin/env python3
"""T3 on T2 (Stage 3 item 8): seeded breakage in generated workspaces, so CI checks the rule
checks' recall and precision on workspaces like the ones Create makes, without Sean's.

For each corpus/t2/<id>/, a copy gets the self-contained planted files of corpus/t3/seeded/ (each
one defect, with its check and severity in that answer key). `sy check --dialect wsx` on the copy
must report exactly those defects on top of what it reports for the clean workspace: recall and
precision 100%.

Usage: python3 scripts/t3-on-t2.py <sy-binary>
"""
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
T2 = REPO / "corpus" / "t2"
SEEDED = REPO / "corpus" / "t3" / "seeded"

# Planted files that carry their defect alone: no other file, view or fact is involved.
PLANTED = [
    "stray/data.bin",
    "06-context/memory/dangling.md",
    "06-context/memory/old.md",
    "06-context/memory/unreadable.md",
    "02-shared-references/scaffold.md",
    "03-skills/long/SKILL.md",
    "03-skills/misnamed/SKILL.md",
]
# Files a planted one needs that carry no defect themselves: old.md's successor.
SUPPORT = ["06-context/memory/new.md"]


def check(sy, ws, tmp):
    r = subprocess.run([sy, "check", str(ws), "--dialect", "wsx", "--db", str(Path(tmp) / f"{ws.name}.db"), "--json", "--all"],
                       capture_output=True, text=True)
    try:
        issues = json.loads(r.stdout)["issues"]
    except (json.JSONDecodeError, KeyError):
        raise SystemExit(f"sy check failed on {ws}: {r.stderr}")
    return {(i["check"], i["severity"], i["nodes"][0] if i["nodes"] else "") for i in issues if not i["summary"].startswith("Migration pending")}


def main(sy):
    key = json.loads((SEEDED / "answers.json").read_text())["issues"]
    want = {(k["check"], k["severity"], k["path"]) for k in key if k["path"] in PLANTED}
    missing_key = [p for p in PLANTED if not any(k["path"] == p for k in key)]
    if missing_key:
        raise SystemExit(f"no answer for {missing_key}")
    failed = False
    with tempfile.TemporaryDirectory() as tmp:
        for src in sorted(d for d in T2.iterdir() if d.is_dir()):
            clean = check(sy, src, tmp)
            ws = Path(tmp) / src.name
            shutil.copytree(src, ws, symlinks=True)
            for rel in PLANTED + SUPPORT:
                (ws / rel).parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(SEEDED / rel, ws / rel)
            found = check(sy, ws, tmp) - clean
            hit = found & want
            extra = found - want
            recall = len(hit) / len(want)
            precision = len(hit) / len(found) if found else 1.0
            ok = recall == 1.0 and precision == 1.0
            failed |= not ok
            print(f"{src.name}: recall {recall:.0%}, precision {precision:.0%}")
            for m in sorted(want - found):
                print(f"  missed: {m}")
            for e in sorted(extra):
                print(f"  extra: {e}")
    print("T3 on T2:", "FAIL" if failed else "PASS", f"({len(want)} planted defects per workspace)")
    return 1 if failed else 0


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    sys.exit(main(sys.argv[1]))
