#!/usr/bin/env python3
"""The Stage 1 scorecard: exit tests E1–E8 (docs/stage-1/STAGE-1.md) on a pinned snapshot.

  E1  validator parity        scripts/e1-parity.py
  E2  routing equivalence     the routing oracle, replayed (crates/sy-route/tests/oracle.rs)
  E3  full index              `sy index` from nothing, best of three
  E4  one-file update         `sy index` after one file changes, best of three
  E5  load-set answer         the slowest answer in the oracle replay
  E6  byte safety             crates/sy-write/tests/e6.rs on the snapshot
  E7  name ledger             scripts/names-parity.py, with a git copy of the snapshot as the vault
  E8  Windows                 the Windows job of the latest CI run on main

Usage: python3 scripts/scorecard.py --snapshot <dir> --oracle <oracle.jsonl>
                                   [--layout <file>] [--out <dir>] [--publish <file.md>]
Saves the scorecard as JSON and a readable page in --out (default: the sandbox's scorecards
folder, beside the snapshot). Prints and publishes counts and timings only: the snapshot's paths
can name private projects. Exits 1 when a test fails.
"""
import importlib.util
import json
import re
import shutil
import subprocess
import sys
import tempfile
import time
from datetime import datetime, timezone
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
SY = REPO / "target" / "release" / "sy"
LAYOUT = REPO / "docs" / "model" / "dialects" / "snds-workspace.layout.json"


def run(cmd, env=None, cwd=None, timeout=None):
    full = None
    if env:
        import os
        full = {**os.environ, **env}
    return subprocess.run(cmd, cwd=cwd or REPO, env=full, capture_output=True, text=True, timeout=timeout)


def e1(snapshot, layout, tmp):
    out_json = tmp / "e1.json"
    # The official skills validator, when it's installed beside the snapshots (corpus/README.md).
    validator = snapshot.parent / "skills-ref-venv" / "bin" / "skills-ref"
    extra = ["--skills-ref", str(validator)] if validator.exists() else []
    out = run([sys.executable, str(REPO / "scripts" / "e1-parity.py"), str(snapshot), str(SY), str(layout),
               "--json", str(out_json), "--evidence", str(tmp / "e1-evidence.json"), *extra])
    if not out_json.exists():
        return {"pass": False, "measure": "no result", "detail": out.stderr.strip()[-300:]}
    r = json.loads(out_json.read_text())
    t = r["total"]
    skipped = [k for k, p in r["parts"].items() if "skipped" in p]
    return {"pass": r["pass"], "measure": f"{t['shared'] + t['explained']} / {t['validators']} found ({r['found_pct']}%)",
            "detail": "; ".join(f"{k}: {p['validators']} validator findings, {p['missed']} missed"
                                for k, p in r["parts"].items() if "skipped" not in p)
            + (f"; skipped: {', '.join(skipped)} (not installed)" if skipped else ""),
            "parts": r["parts"]}


def oracle(snapshot, path):
    out = run(["cargo", "test", "-q", "--release", "-p", "sy-route", "--test", "oracle", "--",
               "--ignored", "--nocapture"], env={"SY_ORACLE": str(path), "SY_ORACLE_BRAIN": str(snapshot)})
    text = out.stdout + out.stderr
    m2 = re.search(r"E2: (\d+) / (\d+) requests identical", text)
    m5 = re.search(r"E5: answers took ([\d.]+) ms on average, ([\d.]+) ms at most", text)
    e2 = {"pass": bool(m2) and m2[1] == m2[2] and out.returncode == 0,
          "measure": f"{m2[1]} / {m2[2]} identical" if m2 else "no result",
          "detail": "" if m2 else text.strip()[-300:]}
    e5 = {"pass": bool(m5) and float(m5[2]) < 50,
          "measure": f"{m5[2]} ms at most" if m5 else "no result",
          "detail": f"{m5[1]} ms on average over the oracle's requests" if m5 else ""}
    return e2, e5


def index_ms(root, layout, db, *extra):
    out = run([str(SY), "index", str(root), "--layout", str(layout), "--db", str(db), "--json", *extra])
    if out.returncode:
        raise RuntimeError(out.stderr.strip())
    return json.loads(out.stdout)


def e3_e4(snapshot, layout, tmp):
    full = []
    for i in range(3):
        r = index_ms(snapshot, layout, tmp / f"full-{i}.sqlite")
        full.append((r["millis"], r["seen"]))
    best, seen = min(full)
    e3 = {"pass": best < 3000, "measure": f"{best} ms", "detail": f"{seen} files, best of three"}
    copy = tmp / "e4"
    shutil.copytree(snapshot, copy, symlinks=True)
    for p in [copy, *copy.rglob("*")]:
        if not p.is_symlink():
            p.chmod(p.stat().st_mode | 0o200)
    db = tmp / "e4.sqlite"
    index_ms(copy, layout, db)
    note = next(p for p in sorted(copy.rglob("*.md")) if ".obsidian" not in p.parts)
    rel = note.relative_to(copy).as_posix()
    # E4 is the watcher's path: a change event names the file, and only it is read.
    targeted, rewalk, walls = [], [], []
    for i in range(3):
        with note.open("a", encoding="utf-8") as f:
            f.write(f"\nE4 change {i}\n")
        t = time.perf_counter()
        r = index_ms(copy, layout, db, "--changed", rel)
        walls.append((time.perf_counter() - t) * 1000)
        if r["parsed"] != 1:
            return e3, {"pass": False, "measure": f"{r['parsed']} files read", "detail": "expected exactly one"}
        targeted.append(r["millis"])
        with note.open("a", encoding="utf-8") as f:
            f.write(f"\nE4 rewalk {i}\n")
        rewalk.append(index_ms(copy, layout, db)["millis"])
    e4 = {"pass": min(targeted) < 100, "measure": f"{min(targeted)} ms",
          "detail": f"the changed file, as the watcher sends it; best of three; {min(walls):.0f} ms including "
                    f"starting the command. A full re-walk that finds it takes {min(rewalk)} ms"}
    return e3, e4


def e6(snapshot):
    out = run(["cargo", "test", "-q", "--release", "-p", "sy-write", "--test", "e6", "--",
               "--ignored", "--nocapture"], env={"SY_T1_ROOT": str(snapshot)})
    m = re.search(r"E6 on T1: (\d+) text files, (\d+) frontmatter edits, (\d+) text edits, (\d+) refused, (\d+) changed", out.stdout)
    if not m:
        return {"pass": False, "measure": "no result", "detail": (out.stdout + out.stderr).strip()[-300:]}
    return {"pass": out.returncode == 0 and m[5] == "0", "measure": f"{m[5]} files changed outside the edit",
            "detail": f"{m[1]} text files ({m[2]} frontmatter edits, {m[3]} text edits), {m[4]} binary files refused"}


def e7(snapshot, tmp):
    spec = importlib.util.spec_from_file_location("e1_parity", REPO / "scripts" / "e1-parity.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    vault = mod.working_copy(snapshot, tmp / "e7")
    out = run([sys.executable, str(REPO / "scripts" / "names-parity.py"), str(SY), "--vault", str(vault)])
    lines = [l.strip() for l in out.stdout.splitlines() if "identical" in l]
    return {"pass": out.returncode == 0, "measure": "identical" if out.returncode == 0 else "differs",
            "detail": "; ".join(lines)[:300]}


def e8():
    out = run(["gh", "run", "list", "--branch", "main", "--limit", "1", "--json", "databaseId,headSha,status,conclusion"])
    try:
        latest = json.loads(out.stdout)[0]
    except (json.JSONDecodeError, IndexError):
        return {"pass": False, "measure": "no CI run found", "detail": out.stderr.strip()[-200:]}
    jobs = json.loads(run(["gh", "run", "view", str(latest["databaseId"]), "--json", "jobs"]).stdout or "{}").get("jobs", [])
    win = next((j for j in jobs if "windows" in j["name"].lower()), None)
    head = run(["git", "rev-parse", "HEAD"]).stdout.strip()
    same = latest["headSha"] == head
    return {"pass": bool(win) and win["conclusion"] == "success",
            "measure": win["conclusion"] if win else "no Windows job",
            "detail": f"CI run {latest['databaseId']} on {latest['headSha'][:7]}"
            + ("" if same else f" (this checkout is {head[:7]})")}


def page(card):
    rows = "\n".join(f"| {k} | {v['name']} | {v['target']} | {v['measure']} | {'pass' if v['pass'] else '**FAIL**'} | {v['detail']} |"
                     for k, v in card["tests"].items())
    return f"""# Stage 1 scorecard

**Snapshot:** {card['snapshot']['set']} (workspace commit `{card['snapshot']['commit']}`, {card['snapshot']['files']} files).
**Engine:** `{card['engine']}`. **Run:** {card['run']}. **Result:** {card['passed']} of {len(card['tests'])} exit tests pass.

| # | Test | Target | Measure | Result | Detail |
|---|---|---|---|---|---|
{rows}

_Made by `scripts/scorecard.py`. Counts and timings only: the snapshot's paths stay on Sean's Mac._
"""


TARGETS = {
    "E1": ("Validator parity", "100%; every difference explained"),
    "E2": ("Routing equivalence", "100% identical"),
    "E3": ("Full index", "under 3 s"),
    "E4": ("One-file update", "under 100 ms"),
    "E5": ("Load-set answer", "under 50 ms"),
    "E6": ("Byte safety", "0 files"),
    "E7": ("Name ledger in the engine", "identical"),
    "E8": ("Windows", "passes"),
}


def main():
    argv = sys.argv[1:]
    opts = {}
    for flag in ("--snapshot", "--oracle", "--layout", "--out", "--publish"):
        if flag in argv:
            i = argv.index(flag)
            opts[flag] = argv[i + 1]
            del argv[i:i + 2]
    if argv or "--snapshot" not in opts or "--oracle" not in opts:
        sys.exit(__doc__)
    snapshot = Path(opts["--snapshot"]).resolve()
    layout = Path(opts.get("--layout", LAYOUT)).resolve()
    manifest = json.loads(Path(f"{snapshot}.snapshot.json").read_text())
    out_dir = Path(opts.get("--out", snapshot.parent / "scorecards"))
    build = run(["cargo", "build", "-q", "--release", "-p", "sy"])
    if build.returncode:
        sys.exit(build.stderr)
    results = {}
    with tempfile.TemporaryDirectory(prefix="sy-score-") as tmp:
        tmp = Path(tmp)
        results["E1"] = e1(snapshot, layout, tmp)
        results["E2"], results["E5"] = oracle(snapshot, Path(opts["--oracle"]).resolve())
        results["E3"], results["E4"] = e3_e4(snapshot, layout, tmp)
        results["E6"] = e6(snapshot)
        results["E7"] = e7(snapshot, tmp)
        results["E8"] = e8()
    tests = {}
    for key in sorted(results):
        name, target = TARGETS[key]
        tests[key] = {"name": name, "target": target, **results[key]}
        print(f"{key} {name:26} {'pass' if results[key]['pass'] else 'FAIL':5} {results[key]['measure']}")
    now = datetime.now(timezone.utc).astimezone()
    card = {
        "run": now.isoformat(timespec="seconds"),
        "snapshot": {k: manifest[k] for k in ("set", "commit", "taken", "files")},
        "engine": run(["git", "rev-parse", "--short", "HEAD"]).stdout.strip(),
        "passed": sum(t["pass"] for t in tests.values()),
        "tests": tests,
    }
    out_dir.mkdir(parents=True, exist_ok=True)
    stem = f"{now:%Y-%m-%dT%H%M}-{manifest['set']}@{manifest['commit']}"
    (out_dir / f"{stem}.json").write_text(json.dumps(card, indent=2) + "\n")
    (out_dir / f"{stem}.md").write_text(page(card))
    print(f"{card['passed']} of {len(tests)} pass. Saved {out_dir / stem}.json and .md")
    if "--publish" in opts:
        Path(opts["--publish"]).write_text(page(card))
    return 0 if card["passed"] == len(tests) else 1


if __name__ == "__main__":
    sys.exit(main())
