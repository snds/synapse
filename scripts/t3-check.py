#!/usr/bin/env python3
"""Seeded breakage (T3) in CI: `sy check` against the answer key of a synthetic workspace with one
of each defect (corpus/t3/seeded/answers.json). Recall and precision must both be 100%: every
planted defect found, nothing else reported.

Then `sy check --fix` on a copy: the mechanical fixes the key names are made and the rest left,
and `sy undo` puts every byte back.

Usage: python3 scripts/t3-check.py <sy-binary> [--layout <file>]
Exits 1 on any difference.
"""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
SEEDED = REPO / "corpus" / "t3" / "seeded"
LAYOUT = REPO / "docs" / "model" / "dialects" / "snds-workspace.layout.json"


def sy(binary, *args):
    out = subprocess.run([binary, *args], capture_output=True, text=True)
    return out.returncode, out.stdout, out.stderr


def keys(report):
    real = {(i["check"], i["severity"], i["nodes"][0]) for i in report["issues"] if i["severity"] != "info"}
    pending = {}
    for i in report["issues"]:
        if i["severity"] == "info":
            pending[i["check"]] = pending.get(i["check"], 0) + i["count"]
    return real, pending


def snapshot(root):
    return {p.relative_to(root).as_posix(): p.read_bytes() for p in sorted(root.rglob("*")) if p.is_file()}


def main():
    argv = sys.argv[1:]
    layout = str(LAYOUT)
    if "--layout" in argv:
        i = argv.index("--layout")
        layout = argv[i + 1]
        del argv[i:i + 2]
    if len(argv) != 1:
        sys.exit(__doc__)
    binary = str(Path(argv[0]).resolve())
    key = json.loads((SEEDED / "answers.json").read_text())
    want = {(k["check"], k["severity"], k["path"]) for k in key["issues"]}
    failed = False
    with tempfile.TemporaryDirectory(prefix="sy-t3-") as tmp:
        tmp = Path(tmp)
        ws = tmp / "seeded"
        shutil.copytree(SEEDED, ws, ignore=shutil.ignore_patterns("answers.json"))
        settled = time.time() - 60  # past the writer's quiet period, however fresh the checkout
        for p in ws.rglob("*"):
            os.utime(p, (settled, settled))
        db = str(tmp / "ix.sqlite")
        _, out, err = sy(binary, "check", str(ws), "--layout", layout, "--db", db, "--json")
        got, pending = keys(json.loads(out or "{}") if out else sys.exit(err))
        found, extra = want & got, got - want
        print(f"T3 seeded: {len(found)} of {len(want)} planted defects found (recall "
              f"{100 * len(found) / len(want):.0f}%), {len(extra)} extra (precision "
              f"{100 * len(found) / max(1, len(got)):.0f}%)")
        for k in sorted(want - got):
            print("  missed:", *k)
        for k in sorted(extra):
            print("  extra: ", *k)
        if pending != key["pending"]:
            print(f"  migration groups differ: {pending} != {key['pending']}")
        failed |= bool(want - got or extra or pending != key["pending"])

        before = snapshot(ws)
        code, out, err = sy(binary, "check", str(ws), "--layout", layout, "--db", db, "--json", "--fix")
        fix = json.loads(out)["fix"] if out else {}
        fixed = sorted({c for c, _ in fix.get("fixed", [])})
        left = sorted({l["check"] for l in fix.get("left", []) if l["check"] not in key["pending"]})
        print(f"T3 --fix: fixed {fixed}; left for review {left}")
        if fixed != sorted(key["fix"]["fixed"]) or not set(key["fix"]["left"]) <= set(left):
            print("  the fixes differ from the key")
            failed = True
        changed = sorted(p for p, b in snapshot(ws).items() if before.get(p) != b)
        code, out, err = sy(binary, "undo", str(ws), "--db", db)
        restored = snapshot(ws) == before
        print(f"T3 undo: {len(changed)} files fixed, then {'every byte put back' if restored else 'NOT restored'} ({out.strip() or err.strip()})")
        failed |= not changed or not restored
    print("T3: FAIL" if failed else "T3: PASS")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
