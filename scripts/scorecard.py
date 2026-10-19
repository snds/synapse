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

With --stage 2, the Stage 2 exit tests (docs/stage-2/STAGE-2.md, item 17) instead. Each
automated one runs; the rest say what they wait for:

  S2  Obsidian round trip     the fight guard's test; the replay with Obsidian waits for Sean's Mac
  S3  editor round trip       the service's edge cases, and the editor over the snapshot
  S4  notice time             the service test that times a save to the index
  S5  fact consistency        the service test that applies impact reviews through the API
  S6  identity survival       the service test that renames a file
  S7  value round trip        the app's format tests
  S8  agent apps detection    scripts/surface-parity.py
  S9  resident cost           the running service's memory and CPU while idle
  S10 accessibility           axe-core on every screen, contrast by APCA; the keyboard walk-through waits
  S11 Windows parity          the Windows job of the latest CI run, and the Windows PC
  S12 clean uninstall         waits for packaging (item 16)
  S13 only you reach it       the API test (hello first, the socket's folder and file modes)
  S14 locked means locked     the lock test with a test key; the real providers wait for signing

Usage: python3 scripts/scorecard.py --snapshot <dir> --oracle <oracle.jsonl>
                                   [--layout <file>] [--out <dir>] [--publish <file.md>]
       python3 scripts/scorecard.py --stage 2 --snapshot <dir> [--out <dir>] [--publish <file.md>]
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


def cargo_test(test_name, *, crate="sy-service", target="service"):
    """Runs one test; its result and its printed lines."""
    out = run(["cargo", "test", "-q", "--release", "-p", crate, "--test", target, "--", test_name,
               "--exact", "--nocapture"], timeout=900)
    return out.returncode == 0, out.stdout + out.stderr


def waiting(why):
    return {"pass": None, "measure": "waiting", "detail": why}


def s2(snapshot):
    ok, _ = cargo_test("conformance_drafts_fixes_and_never_fights")
    if not ok:
        return {"pass": False, "measure": "fight guard fails", "detail": "conformance_drafts_fixes_and_never_fights"}
    # The live session's result, from scripts/s2-roundtrip.py compare, beside the snapshot. Counts only.
    result = snapshot.parent / "s2-vault.result.json"
    if not result.is_file():
        return {"pass": None, "measure": "fight guard tested",
                "detail": "A file whose fix is undone twice in a minute is set aside and the service asks. "
                          "The session with Obsidian and its Linter waits for Sean (s2-roundtrip.py; its "
                          "test vault is made)."}
    r = json.loads(result.read_text())
    return {"pass": bool(r.get("pass")), "measure": f"{r.get('unexpected', '?')} files changed outside the intended edits",
            "detail": f"the session on the test vault: {r.get('intended', 0)} intended edits, {r.get('changed', 0)} "
                      f"changed, {r.get('added', 0)} added, {r.get('removed', 0)} removed; the fight guard tested"}


def s3(snapshot):
    ok, _ = cargo_test("s3_the_edge_cases_round_trip")
    out = run(["node", "--test", "--test-name-pattern=S3", "src/lib/doc.test.ts"], cwd=REPO / "app",
              env={"S3_ROOT": str(snapshot)}, timeout=900)
    m = re.search(r"S3 editor: (\d+) files, (\d+) changed, (\d+) read-only", out.stdout)
    if not m:
        return {"pass": False, "measure": "no result", "detail": (out.stdout + out.stderr).strip()[-300:]}
    return {"pass": ok and out.returncode == 0 and m[2] == "0", "measure": f"{m[2]} bytes changed",
            "detail": f"the service: 14 edge cases {'unchanged' if ok else 'CHANGED'}; the editor: {m[1]} "
                      f"snapshot files and the edge cases, {m[3]} read-only (not UTF-8)"}


def s4():
    ok, text = cargo_test("a_saved_file_is_indexed_within_a_second")
    m = re.search(r"S4: indexed (\d+) ms after the save", text)
    if not m:
        return {"pass": False, "measure": "no result", "detail": text.strip()[-300:]}
    ms = int(m[1])
    return {"pass": ok and ms < 1000, "measure": f"{ms} ms", "detail": "a new file, from the save to the index"}


def from_test(name, measure, detail):
    ok, text = cargo_test(name)
    return {"pass": ok, "measure": measure if ok else "fails", "detail": detail if ok else text.strip()[-300:]}


def s7():
    out = run(["node", "--test", "src/lib/format.test.ts"], cwd=REPO / "app", timeout=300)
    m = re.search(r"# pass (\d+)", out.stdout) or re.search(r"pass (\d+)", out.stdout)
    return {"pass": out.returncode == 0, "measure": "100% identical" if out.returncode == 0 else "differs",
            "detail": f"{m[1] if m else '?'} format tests over 12 locales and 4 time zones; changing the region "
                      "writes only the app's settings, never the workspace"}


def s8():
    out = run([sys.executable, str(REPO / "scripts" / "surface-parity.py"), str(SY)], timeout=300)
    last = out.stdout.strip().splitlines()[-1] if out.stdout.strip() else out.stderr.strip()[-200:]
    return {"pass": out.returncode == 0, "measure": "0 writes" if out.returncode == 0 else "differs",
            "detail": f"{last}; detection only reads. The Windows PC's run waits for PC time."}


def cpu_seconds(text):
    parts = [float(x) for x in text.strip().replace("-", ":").split(":")]
    total = 0.0
    for x in parts:
        total = total * 60 + x
    return total


def s9():
    if sys.platform == "win32":
        return waiting("measured on the Mac; the Windows PC's run waits for PC time")
    exe = REPO / "target" / "release" / "sy-service"
    build = run(["cargo", "build", "-q", "--release", "-p", "sy-service"], timeout=900)
    if build.returncode:
        return {"pass": False, "measure": "no build", "detail": build.stderr.strip()[-300:]}
    running = run(["pgrep", "-x", "sy-service"]).stdout.split()
    started = None
    if running:
        pid = running[0]
    else:
        started = subprocess.Popen([str(exe)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        pid = str(started.pid)
        time.sleep(20)  # the first index and checks
    try:
        def sample():
            out = run(["ps", "-o", "rss=,time=", "-p", pid]).stdout.split()
            return int(out[0]), cpu_seconds(out[1])
        rss0, cpu0 = sample()
        t0 = time.time()
        time.sleep(20)
        rss1, cpu1 = sample()
        pct = (cpu1 - cpu0) / (time.time() - t0) * 100
    except (IndexError, ValueError):
        return {"pass": False, "measure": "the service stopped", "detail": "it exited before it could be measured"}
    finally:
        if started:
            started.terminate()
    mb = max(rss0, rss1) / 1024
    return {"pass": mb < 100 and pct < 1, "measure": f"{mb:.0f} MB, {pct:.1f}% CPU",
            "detail": ("the running copy" if not started else "a copy started for this run") +
                      ", idle for 20 s, on the workspace in its settings"}


def s10():
    build = run(["npx", "vite", "build"], cwd=REPO / "app", timeout=600)
    if build.returncode:
        return {"pass": False, "measure": "no build", "detail": build.stderr.strip()[-300:]}
    out = run(["node", "scripts/a11y.mjs"], cwd=REPO / "app", timeout=900)
    m = re.search(r"S10 axe-core: (\d+) screens × (\d+) themes; (\d+) findings, (\d+) serious", out.stdout)
    if not m:
        return {"pass": False, "measure": "no result", "detail": (out.stdout + out.stderr).strip()[-300:]}
    if m[4] != "0":
        return {"pass": False, "measure": f"{m[4]} serious", "detail": out.stdout.strip()[-300:]}
    c = re.search(r"APCA Bronze (\d+) elements below; Silver\+ (\d+); WCAG fallback (\d+); (\d+) couldn't be measured", out.stdout)
    contrast = (f"APCA Bronze {c[1]} below, Silver+ target {c[2]} below, WCAG fallback {c[3]}, {c[4]} not measurable; "
                if c else "")
    # A clean automated run is necessary, not sufficient: rules find about a third of real problems.
    return {"pass": None, "measure": f"axe: {m[4]} serious",
            "detail": f"axe-core, WCAG 2.2 A and AA with contrast by APCA Bronze, on {m[1]} screens in {m[2]} themes: "
                      f"{contrast}the graph has a list version. Every action by keyboard, and a screen-reader pass, "
                      "wait for a person."}


def s11():
    w = e8()
    return {"pass": None if w["pass"] else False, "measure": f"CI: {w['measure']}",
            "detail": w["detail"] + ". Every test on the Windows PC waits for PC time (item 15)."}


def stage2(snapshot):
    return {
        "S2": s2(snapshot),
        "S3": s3(snapshot),
        "S4": s4(),
        "S5": from_test("s5_an_applied_review_leaves_no_drift", "0 out of date",
                        "a JSON home with its slot, and a baton home with its slot and a view, applied through the API"),
        "S6": from_test("a_rename_keeps_its_id_and_a_burst_is_one_walk", "100%",
                        "a renamed file keeps its ID; moves in Finder, Obsidian and git are the same rename to the watcher"),
        "S7": s7(),
        "S8": s8(),
        "S9": s9(),
        "S10": s10(),
        "S11": s11(),
        "S12": waiting("packaging and the uninstaller come with release (item 16)"),
        "S13": from_test("the_local_api_answers_only_after_hello_and_pushes_events", "refused",
                         "hello first; the socket 0600 in a 0700 folder and the peer's user checked; the Windows pipe "
                         "admits only this user (CI). Not yet tried from a second account."),
        "S14": from_test("locked_means_locked", "0 readable (test key)",
                         "while locked, proposals stay sealed and the API refuses content; Touch ID and Hello "
                         "wait for signing"),
    }


STAGE2 = {
    "S2": ("Obsidian round trip", "0 files; stops and asks"),
    "S3": ("Editor round trip", "0 bytes changed"),
    "S4": ("Notice time", "under 1 s"),
    "S5": ("Fact consistency", "0"),
    "S6": ("Identity survival", "100%"),
    "S7": ("Value round trip", "100% identical; 0 files"),
    "S8": ("Agent apps detection", "all verified found; 0 writes"),
    "S9": ("Resident cost", "under 100 MB; under 1% CPU"),
    "S10": ("Accessibility", "0 serious issues"),
    "S11": ("Windows parity", "passes"),
    "S12": ("Clean uninstall", "0"),
    "S13": ("Only you reach the service", "all refused"),
    "S14": ("Locked means locked", "0"),
}


def page(card):
    word = lambda v: "waiting" if v["pass"] is None else "pass" if v["pass"] else "**FAIL**"
    rows = "\n".join(f"| {k} | {v['name']} | {v['target']} | {v['measure']} | {word(v)} | {v['detail']} |"
                     for k, v in card["tests"].items())
    return f"""# Stage {card.get('stage', 1)} scorecard

**Snapshot:** {card['snapshot']['set']} (workspace commit `{card['snapshot']['commit']}`, {card['snapshot']['files']} files).
**Engine:** `{card['engine']}`. **Run:** {card['run']}. **Result:** {card['passed']} of {len(card['tests'])} exit tests pass{f", {card['waiting']} wait for something outside the code" if card.get('waiting') else ""}.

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
    for flag in ("--snapshot", "--oracle", "--layout", "--out", "--publish", "--stage"):
        if flag in argv:
            i = argv.index(flag)
            opts[flag] = argv[i + 1]
            del argv[i:i + 2]
    stage = opts.get("--stage", "1")
    if argv or "--snapshot" not in opts or stage not in ("1", "2") or (stage == "1" and "--oracle" not in opts):
        sys.exit(__doc__)
    snapshot = Path(opts["--snapshot"]).resolve()
    layout = Path(opts.get("--layout", LAYOUT)).resolve()
    manifest = json.loads(Path(f"{snapshot}.snapshot.json").read_text())
    out_dir = Path(opts.get("--out", snapshot.parent / "scorecards"))
    build = run(["cargo", "build", "-q", "--release", "-p", "sy"])
    if build.returncode:
        sys.exit(build.stderr)
    results = {}
    targets = TARGETS
    if stage == "2":
        results = stage2(snapshot)
        targets = STAGE2
    else:
      with tempfile.TemporaryDirectory(prefix="sy-score-") as tmp:
        tmp = Path(tmp)
        results["E1"] = e1(snapshot, layout, tmp)
        results["E2"], results["E5"] = oracle(snapshot, Path(opts["--oracle"]).resolve())
        results["E3"], results["E4"] = e3_e4(snapshot, layout, tmp)
        results["E6"] = e6(snapshot)
        results["E7"] = e7(snapshot, tmp)
        results["E8"] = e8()
    tests = {}
    for key in sorted(results, key=lambda k: (k[0], int(k[1:]))):
        name, target = targets[key]
        tests[key] = {"name": name, "target": target, **results[key]}
        r = results[key]["pass"]
        print(f"{key:3} {name:26} {'wait' if r is None else 'pass' if r else 'FAIL':5} {results[key]['measure']}")
    now = datetime.now(timezone.utc).astimezone()
    card = {
        "run": now.isoformat(timespec="seconds"),
        "snapshot": {k: manifest[k] for k in ("set", "commit", "taken", "files")},
        "engine": run(["git", "rev-parse", "--short", "HEAD"]).stdout.strip(),
        "stage": int(stage),
        "passed": sum(t["pass"] is True for t in tests.values()),
        "waiting": sum(t["pass"] is None for t in tests.values()),
        "tests": tests,
    }
    out_dir.mkdir(parents=True, exist_ok=True)
    stem = f"{now:%Y-%m-%dT%H%M}-{'stage2-' if stage == '2' else ''}{manifest['set']}@{manifest['commit']}"
    (out_dir / f"{stem}.json").write_text(json.dumps(card, indent=2) + "\n")
    (out_dir / f"{stem}.md").write_text(page(card))
    print(f"{card['passed']} of {len(tests)} pass, {card['waiting']} waiting. Saved {out_dir / stem}.json and .md")
    if "--publish" in opts:
        Path(opts["--publish"]).write_text(page(card))
    failed = sum(t["pass"] is False for t in tests.values())
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
