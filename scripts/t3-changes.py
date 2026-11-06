#!/usr/bin/env python3
"""Planted changes (T3, plan 16 §7, D189): the change evaluator against an answer key.

corpus/t3/changes/workspace has a change ledger with one change of each kind the evaluator must
judge: a trigger thief (regressed), a sound change (holds), a rule nothing reaches (dead) and a
token bloater (regressed). corpus/t3/changes/home holds the route log the dead test reads, so the
run uses it as HOME. `sy changes check --json` must give every change its answer-key verdict and
owner flag: recall and precision 100%, nothing extra. The ledger itself must also match the
change-effect schema, and the run must write nothing.

Usage: python3 scripts/t3-changes.py <sy-binary>
Exits 1 on any difference.
"""
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
CASE = REPO / "corpus" / "t3" / "changes"
SCHEMA = REPO / "schemas" / "v1" / "change-effect.schema.json"


def main():
    if len(sys.argv) != 2:
        print(__doc__)
        return 2
    sy = sys.argv[1]
    key = json.loads((CASE / "answers.json").read_text())["verdicts"]
    problems = []
    with tempfile.TemporaryDirectory() as tmp:
        copy = Path(tmp) / "changes"
        shutil.copytree(CASE, copy)
        ws = copy / "workspace"
        ledger = ws / "06-context" / "change-ledger.jsonl"
        before = ledger.read_bytes()
        env = dict(os.environ, HOME=str(copy / "home"))
        r = subprocess.run([sy, "changes", "check", str(ws), "--json"], capture_output=True, text=True, env=env)
        try:
            # A regressed verdict exits 1, and sy prints to stderr when it doesn't exit 0.
            got = {o["id"]: o for o in json.loads(r.stdout.strip() or r.stderr)}
        except ValueError:
            print(f"sy changes check gave no JSON: {r.stdout}{r.stderr}")
            return 1
        for cid, want in key.items():
            o = got.get(cid)
            if o is None:
                problems.append(f"{cid}: missed ({want['planted']})")
            elif (o["verdict"], o["needs_owner"]) != (want["verdict"], want["needs_owner"]):
                problems.append(f"{cid}: {o['verdict']} (owner {o['needs_owner']}), the key says {want['verdict']} (owner {want['needs_owner']}): {o['evidence']}")
        for cid in sorted(set(got) - set(key)):
            problems.append(f"{cid}: not in the key, but judged {got[cid]['verdict']}")
        if ledger.read_bytes() != before:
            problems.append("check without --write changed the ledger")
        try:
            from jsonschema import Draft202012Validator
        except ImportError:
            print("jsonschema isn't installed: the ledger's schema check is skipped")
        else:
            v = Draft202012Validator(json.loads(SCHEMA.read_text()))
            for n, line in enumerate(before.decode().splitlines(), 1):
                errs = list(v.iter_errors(json.loads(line)))
                if errs:
                    problems.append(f"ledger line {n} doesn't match the schema: {errs[0].message[:100]}")
        found = sum(1 for cid in key if cid in got and got[cid]["verdict"] == key[cid]["verdict"])
        print(f"planted changes: {found} of {len(key)} judged as the key says, {len(set(got) - set(key))} extra")
    for p in problems:
        print(f"  {p}")
    print("T3 changes: PASS" if not problems else "T3 changes: FAIL")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
