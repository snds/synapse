#!/usr/bin/env python3
"""Check corpus T2 (Stage 3 item 8) with the engine: each generated workspace is read in full,
has what its profile asked for, and routes in the engine exactly as it routes itself.

For each corpus/t2/<id>/:
  - `sy import inventory`: the wsx dialect, 100% accounted for.
  - expected.json: every skill and project exists, and each skill's first trigger loads it.
  - Routing parity: every trigger, bare and in the carrier sentence, asked of the workspace's own
    router (`09-tools/skill-loadset.py`, which runs wsx's `loadset`) and of `sy route`; the
    ordered skill paths must be identical.
  - `sy check`: its critical and high issues, against the known ones in expected.json (a new one
    fails; a known one gone is reported, so the list shrinks).
  - `sy score --corpus T2`: a copy import of each passes every gate, except that gate 3 may fail
    on errors the workspace itself already has (wsx's known issues): the import adds none.
  - **Create on T2** (Stage 3 item 9, toward C12): `sy create` from the same profile makes a
    workspace that passes the Create gate with no issue at any severity, has every skill, project
    and note wsx's has, and loads each expected route's skill, as wsx's does.

Usage: python3 scripts/t2-check.py <path to sy>
"""
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
T2 = REPO / "corpus" / "t2"
CARRIER = "Request for help with: {t}."
ROW = re.compile(r"^\s*\[(?:hub|spoke)\s*\]\s+(\S+)\s+\(")


def own_router(ws, utterance):
    r = subprocess.run([sys.executable, "09-tools/skill-loadset.py", utterance], cwd=ws, capture_output=True, text=True)
    if r.returncode != 0:
        raise SystemExit(f"{ws.name}: its own router failed on {utterance!r}: {r.stderr}")
    return [m.group(1) for line in r.stdout.splitlines() if (m := ROW.match(line))]


def engine(sy, ws, utterances):
    out = []
    for u in utterances:
        r = subprocess.run([sy, "route", str(ws), u, "--json"], capture_output=True, text=True)
        if r.returncode != 0:
            raise SystemExit(f"{ws.name}: sy route failed on {u!r}: {r.stderr}")
        out.append(json.loads(r.stdout)["paths"])
    return out


def issues(sy, ws):
    with tempfile.TemporaryDirectory() as tmp:
        # A throwaway index: the check reads the folder fresh, and the app's own index is untouched.
        r = subprocess.run([sy, "check", str(ws), "--dialect", "wsx", "--db", str(Path(tmp) / "index.db"), "--json", "--all"],
                           capture_output=True, text=True)
    data = json.loads(r.stdout)
    return sorted({f"{i['check']} {i['nodes'][0] if i['nodes'] else ''}" for i in data["issues"] if i["severity"] in ("critical", "high")})


def main(sy):
    failed = False
    dirs = sorted(d for d in T2.iterdir() if d.is_dir())
    for ws in dirs:
        exp = json.loads((T2 / f"{ws.name}.expected.json").read_text())
        problems = []
        inv = json.loads(subprocess.run([sy, "import", "inventory", str(ws), "--json"], capture_output=True, text=True).stdout)
        if inv["dialect"]["dialect"] != exp["dialect"]:
            problems.append(f"detected as {inv['dialect']['dialect']}")
        if inv["accounted"] != 1.0:
            problems.append(f"{inv['accounted']:.1%} accounted for; unknown: {inv['unknown'][:5]}")
        for s in exp["skills"]:
            if not (ws / "03-skills" / s / "SKILL.md").is_file():
                problems.append(f"no skill {s}")
        for p in exp["projects"]:
            if not (ws / "07-projects" / p).is_dir():
                problems.append(f"no project {p}")
        triggers = []
        for f in sorted((ws / "03-skills").glob("*/SKILL.md")):
            m = re.search(r"^triggers:\s*\[(.*)\]\s*$", f.read_text(), re.M)
            if m:
                triggers += [t.strip() for t in m.group(1).split(",") if t.strip()]
        requests = []
        for t in triggers:
            requests += [t, CARRIER.format(t=t)]
        requests += [r["request"] for r in exp["routes"]]
        got = engine(sy, ws, requests)
        same = 0
        for u, mine in zip(requests, got):
            theirs = own_router(ws, u)
            if mine == theirs:
                same += 1
            elif len(problems) < 12:
                problems.append(f"routes differ on {u!r}: engine {mine}, its own {theirs}")
        for r in exp["routes"]:
            paths = engine(sy, ws, [r["request"]])[0]
            if f"03-skills/{r['loads']}/SKILL.md" not in paths:
                problems.append(f"{r['request']!r} doesn't load {r['loads']}: {paths}")
        found = issues(sy, ws)
        known = sorted(exp.get("known_issues", []))
        new = [i for i in found if i not in known]
        gone = [i for i in known if i not in found]
        if new:
            problems.append(f"new critical or high issues: {new[:5]}")
        status = "ok" if not problems else "FAIL"
        print(f"{ws.name}: {status} — {inv['coverage']['files']} files, routing {same}/{len(requests)} identical"
              + (f", {len(known)} known issues" if known else "") + (f", {len(gone)} known issues gone" if gone else ""))
        for p in problems:
            print(f"  {p}")
        failed |= bool(problems)
    r = subprocess.run([sy, "score", "--corpus", "T2", "--json"], capture_output=True, text=True)
    try:
        cards = json.loads(r.stdout or r.stderr)
    except json.JSONDecodeError:
        raise SystemExit(f"sy score --corpus T2 failed: {r.stderr}")
    for name, card in sorted(cards.items()):
        bad = []
        for g in card["gates"]:
            if g["passed"] is not False:
                continue
            inherited = re.match(r"(\d+) critical or high issues in the output, (\d+) of them already in the source", g["value"])
            if g["metric"] == 3 and inherited and inherited.group(1) == inherited.group(2):
                continue
            bad.append(f"gate {g['metric']} {g['name']}: {g['value']}")
        if bad:
            failed = True
            print(f"{name}: the copy import FAILS")
            for b in bad:
                print(f"  {b}")
    print(f"scorecards: {len(cards)} copy imports, " + ("a gate fails" if failed else "no gate fails but for errors the source has"))
    with tempfile.TemporaryDirectory() as tmp:
        for ws in dirs:
            exp = json.loads((T2 / f"{ws.name}.expected.json").read_text())
            out = Path(tmp) / ws.name
            r = subprocess.run([sy, "create", str(T2 / "profiles.json"), "--only", ws.name, "--out", str(out), "--no-git", "--json"], capture_output=True, text=True)
            problems = []
            made = json.loads(r.stdout or r.stderr) if (r.stdout or r.stderr).strip().startswith("{") else None
            if made is None:
                problems.append(f"sy create failed: {r.stdout}{r.stderr}")
            else:
                if made["errors"]:
                    problems.append(f"the Create gate: {[e['check'] for e in made['errors']][:5]}")
                checked = subprocess.run([sy, "check", str(out), "--dialect", "snds-workspace", "--db", str(Path(tmp) / f"{ws.name}.db"), "--json", "--all"],
                                         capture_output=True, text=True)
                found = json.loads(checked.stdout)["issues"]
                # Each of the person's skills is an outline until it's written; nothing else.
                outlines = [i for i in found if i["check"] == "skills.outline"]
                others = [i for i in found if i["check"] != "skills.outline"]
                if others:
                    problems.append(f"{len(others)} issues: {[(i['severity'], i['check']) for i in others][:5]}")
                if len(outlines) != len(exp["skills"]):
                    problems.append(f"{len(outlines)} outlines for {len(exp['skills'])} skills")
                for s_ in exp["skills"]:
                    if not (out / "03-skills" / s_ / "SKILL.md").is_file():
                        problems.append(f"no skill {s_}")
                for p_ in exp["projects"]:
                    if not (out / "07-projects" / p_ / "SESSION-STATE.md").is_file():
                        problems.append(f"no project {p_}")
                for k in exp["knowledge"]:
                    if not (out / k).is_file():
                        problems.append(f"no note {k}")
                for route in exp["routes"]:
                    mine = engine(sy, out, [route["request"]])[0]
                    theirs = engine(sy, ws, [route["request"]])[0]
                    want = f"03-skills/{route['loads']}/SKILL.md"
                    if want not in mine:
                        problems.append(f"{route['request']!r} doesn't load {route['loads']} in the created workspace: {mine}")
                    if want in theirs and want not in mine:
                        problems.append(f"wsx's loads {route['loads']} for {route['request']!r}; the created one doesn't")
            failed |= bool(problems)
            print(f"create {ws.name}: {'ok' if not problems else 'FAIL'}" + (f" — {made['files']} files, no issues" if made and not problems else ""))
            for p_ in problems:
                print(f"  {p_}")
    print("T2:", "FAIL" if failed else "PASS", f"({len(dirs)} workspaces)")
    return 1 if failed else 0


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    sys.exit(main(sys.argv[1]))
