#!/usr/bin/env python3
"""filing-check.py — where agent work goes, and whether it is done (the filing rules).

The rules live in filing-rules.json. This tool reads them, answers "where does this go?", and checks
that every ticked item in a backlog file has its date and a link to the result. It needs only the
Python standard library and the rules folder, so the two can be copied together into any workspace.
It never edits a backlog, calls a tracker, or opens a link.

Usage:
  filing-check.py check [--root DIR]             check every backlog file, project line, and setting
  filing-check.py list FILE [--json]             each item in one backlog file, and whether it is finished
  filing-check.py where --project DIR [--repo URL] [--public yes|no] [--other-owner]
  filing-check.py where --workspace              where work that isn't about a project goes
  filing-check.py cases [FILE]                   run the shared examples
  filing-check.py render [--check]               write filing-rules.md from filing-rules.json
  filing-check.py --self-test

  --rules DIR       the rules folder (default: beside this file, then ../02-shared-references/filing-rules)
  --settings FILE   this workspace's settings (default: filing-settings.json in or beside the rules folder)

Exit codes: 0 fine · 1 a problem was found · 2 could not run. Python 3.9+.
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any, Dict, List, Optional, Tuple

sys.dont_write_bytecode = True

HERE = Path(__file__).resolve().parent
SKIP_DIRS = {".git", "node_modules", "_archive", "dist", "build", ".venv"}

LINE = re.compile(r"^[ \t]*(?:[-*+>][ \t]+)*(?:\*\*|__)?work goes to:?(?:\*\*|__)?:?[ \t]*(.*?)[ \t]*$", re.I)
ITEM = re.compile(r"^[-*+] \[([ xX])\][ \t]+(.+?)[ \t]*$")
FIELD = re.compile(r"^[ \t]+[-*+][ \t]+(?:\*\*)?(Now|Done when|Proof|Done)(?:\*\*)?:(?:\*\*)?[ \t]*(.*?)[ \t]*$", re.I)
DATE = re.compile(r"\b(\d{4}-\d{2}-\d{2})\b")
LINK = re.compile(r"https?://[^\s<>)\]]+|\[[^\]]+\]\(([^)\s]+)\)")

PROBLEMS = {
    "no_date": "ticked, but its Done line has no date (YYYY-MM-DD)",
    "no_link": "ticked, but its Done line has no link to the result",
    "done_not_ticked": "has a Done line, but its box isn't ticked",
    "no_now": "doesn't say what is true now (Now:)",
    "no_done_when": "doesn't say what done looks like (Done when:)",
    "no_proof": "has no link that shows the need (Proof:)",
}


class CannotRun(Exception):
    pass


# ------------------------------------------------------------------ the rules, as functions

def parse_line(text: Optional[str]) -> Optional[List[str]]:
    """["Linear", "ENG"] from "Work goes to: Linear, ENG"; None when it names nothing."""
    if not text:
        return None
    m = LINE.match(text)
    parts = [p.strip(" `*_.") for p in (m.group(1) if m else "").split(",")]
    parts = [p for p in parts if p]
    return parts or None


def is_github(tracker: str) -> bool:
    return tracker.lower().startswith("github")


def route(item: Dict[str, Any], backlog_name: str = "BACKLOG.md") -> Dict[str, Any]:
    """Where one piece of work goes. Unknown visibility counts as public."""
    def out(place: str, target: Optional[str], public: bool = False) -> Dict[str, Any]:
        return {"place": place, "target": target, "leave_private_out": public}

    other = item.get("owner") == "other"
    if item.get("about") == "workspace":
        if other:
            return out("ask", None)
        return out("workspace_backlog", item.get("workspace_work") or backlog_name)
    repo = item.get("repo")
    public = bool(repo) and item.get("repo_public") is not False
    named = parse_line(item.get("line"))
    if named:
        return out("tracker", ", ".join(named), public and is_github(named[0]))
    if repo:
        return out("repo_issues", repo, public)
    return out("ask", None) if other else out("backlog_file", backlog_name)


def status(seen: Dict[str, Any]) -> str:
    """What an agent may say about an item, from what it saw at the place the item was filed."""
    if not seen.get("opened"):
        return "cant_tell"
    if not seen.get("closed"):
        return "open"
    return "finished" if has_link(seen.get("result") or "") else "needs_proof"


def has_link(text: str) -> bool:
    """A web address, or a link to a file in the workspace. A path on one computer doesn't count."""
    for m in LINK.finditer(text):
        target = m.group(1)
        if target is None or re.match(r"https?://", target):
            return True
        if not re.match(r"[a-z][a-z0-9+.-]*:|[/~\\#]", target, re.I):
            return True
    return False


def real_date(text: str) -> bool:
    for found in DATE.findall(text):
        try:
            dt.date.fromisoformat(found)
            return True
        except ValueError:
            continue
    return False


def backlog(text: str) -> List[Dict[str, Any]]:
    """Every top-level checkbox: title, line number, status, and what is wrong with it."""
    items: List[Dict[str, Any]] = []
    fence: Optional[str] = None
    current: Optional[Dict[str, Any]] = None
    for n, raw in enumerate(text.splitlines(), 1):
        mark = re.match(r"^\s*(```+|~~~+)", raw)
        if mark:
            if fence is None:
                fence = mark.group(1)[:3]
            elif mark.group(1).startswith(fence):
                fence = None
            continue
        if fence:
            continue
        m = ITEM.match(raw)
        if m:
            current = {"title": m.group(2), "line": n, "ticked": m.group(1) != " ", "fields": {}}
            items.append(current)
            continue
        if raw.strip() and not raw[0].isspace():
            current = None   # a heading or plain text ends the item
        f = FIELD.match(raw)
        if current is not None and f:
            current["fields"].setdefault(f.group(1).lower(), f.group(2))
    for it in items:
        fields, ticked, bad = it.pop("fields"), it.pop("ticked"), []
        done = fields.get("done", "")
        if ticked:
            bad += [] if real_date(done) else ["no_date"]
            bad += [] if has_link(done) else ["no_link"]
            it["status"] = "needs_proof" if bad else "finished"
        else:
            it["status"] = "open"
            bad += ["done_not_ticked"] if done else []
        bad += [] if fields.get("now") else ["no_now"]
        bad += [] if fields.get("done when") else ["no_done_when"]
        bad += [] if has_link(fields.get("proof", "")) else ["no_proof"]
        it["problems"] = bad
    return items


def notes_files(settings: Dict[str, Any]) -> List[str]:
    return list(settings.get("notes_files") or ["README.md"])


def work_lines(text: str) -> List[Tuple[int, str]]:
    """The project's own lines, outside code blocks."""
    found, fenced = [], False
    for n, raw in enumerate(text.splitlines(), 1):
        if re.match(r"^\s*(```|~~~)", raw):
            fenced = not fenced
        elif not fenced and LINE.match(raw) and re.match(r"(?i)[\s>*+_-]*work goes to(?:\*\*|__)?:", raw):
            found.append((n, raw))
    return found


# ------------------------------------------------------------------ the page for people

def render(rules: Dict[str, Any]) -> str:
    w, rec, bf = rules["work"], rules["records"], rules["backlog_file"]
    out = ["---", f"title: {rules['title']}", f"version: {rules['version']}", "status: canonical", "---", "",
           f"# {rules['title']}", "",
           f"_Version {rules['version']}. Written by `filing-check.py render` from `filing-rules.json`. Edit that file, not this one._",
           "", rules["summary"], "", "## Where work goes", "", "| When | It goes to |", "|---|---|"]
    out += [f"| {r['when']} | {r['goes_to']} |" for r in w["routes"]]
    out += ["", f"{w['line_note']} For example: `{w['line_example']}`.", "",
            "## Where context and memories go", "", rec["intro"], "", "| What | It goes to | How |", "|---|---|---|"]
    out += [f"| {k['what']} | {k['goes_to']} | {k['how']} |" for k in rec["kinds"]]
    out += ["", "## What an item says", ""]
    out += [f"- **{f['label']}:** {f['what'][0].lower() + f['what'][1:]}" for f in rules["item"]["fields"]]
    out += ["", rules["item"]["note"], "", "## How an agent knows it's done", ""]
    out += [f"{i}. **{d['title']}.** {d['text']}" for i, d in enumerate(rules["done"], 1)]
    out += ["", "| Say | When |", "|---|---|"] + [f"| {s['says']} | {s['when']} |" for s in rules["statuses"]]
    out += ["", "## Limits", ""] + [f"- {x['text']}" for x in rules["limits"]]
    out += ["", "## The backlog file", "", f"It is named `{bf['name']}`. {bf['note']}", "", "```markdown", *bf["example"], "```",
            "", "## Settings", "", "Names of teams, projects, and folders are settings, not rules. Each workspace keeps its own in `filing-settings.json`.", ""]
    out += [f"- `{s['key']}`: {s['what'][0].lower() + s['what'][1:]}" for s in rules["settings"]]
    return "\n".join(out) + "\n"


# ------------------------------------------------------------------ checking a workspace

def load(path: Path) -> Any:
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as e:
        raise CannotRun(f"can't read {path}: {e}") from e


def find_rules(given: Optional[str]) -> Path:
    spots = [Path(given)] if given else [HERE, HERE.parent / "02-shared-references" / "filing-rules"]
    for s in spots:
        if (s / "filing-rules.json").is_file():
            return s.resolve()
    raise CannotRun("no filing-rules.json in " + " or ".join(str(s) for s in spots))


def find_settings(given: Optional[str], rules_dir: Path) -> Dict[str, Any]:
    if given:
        return load(Path(given))
    for s in (rules_dir / "filing-settings.json", rules_dir.parent / "filing-settings.json"):
        if s.is_file():
            return load(s)
    return {}


def files_under(root: Path) -> List[str]:
    """Paths git knows about, new files included; a plain walk where there is no git."""
    try:
        p = subprocess.run(["git", "-C", str(root), "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
                           capture_output=True, timeout=60)
        if p.returncode == 0:
            return sorted({x for x in p.stdout.decode("utf-8", "replace").split("\0") if x})
    except (OSError, subprocess.TimeoutExpired):
        pass
    out = []
    for base, dirs, names in os.walk(root):
        dirs[:] = [d for d in dirs if d not in SKIP_DIRS]
        out += [(Path(base) / n).relative_to(root).as_posix() for n in names]
    return sorted(out)


def check(root: Path, rules_dir: Path, rules: Dict[str, Any], settings: Dict[str, Any]) -> Tuple[List[str], str]:
    problems: List[str] = []
    name = rules["backlog_file"]["name"]
    notes = notes_files(settings)
    projects = settings.get("projects_dir")
    paths = [p for p in files_under(root) if not SKIP_DIRS & set(p.split("/")[:-1])]
    n_items = n_lines = 0
    said: Dict[str, List[str]] = {}   # project folder -> where its lines are
    for rel in paths:
        base = rel.rsplit("/", 1)[-1]
        full = root / rel
        if base == name and full.is_file():
            for it in backlog(full.read_text(encoding="utf-8", errors="replace")):
                n_items += 1
                problems += [f"{rel}:{it['line']}: \"{it['title']}\" {PROBLEMS[c]}" for c in it["problems"]]
        if base in notes and full.is_file() and (not projects or re.fullmatch(re.escape(projects) + r"/[^/]+/" + re.escape(base), rel)):
            lines = work_lines(full.read_text(encoding="utf-8", errors="replace"))
            n_lines += len(lines)
            for n, raw in lines:
                said.setdefault(rel[:-len(base)], []).append(f"{base}:{n}")
                if parse_line(raw) is None:
                    problems.append(f"{rel}:{n}: \"Work goes to\" names no place")
    problems += [f"{folder or './'} has {len(at)} \"Work goes to\" lines ({', '.join(at)}); keep one" for folder, at in said.items() if len(at) > 1]
    page = rules_dir / "filing-rules.md"
    if not page.is_file() or page.read_text(encoding="utf-8") != render(rules):
        problems.append("filing-rules.md doesn't match filing-rules.json; run: filing-check.py render")
    problems += check_settings(root, rules_dir, rules, settings)
    return problems, f"{n_items} backlog item(s), {n_lines} project line(s), rules {rules['version']}"


def check_settings(root: Path, rules_dir: Path, rules: Dict[str, Any], settings: Dict[str, Any]) -> List[str]:
    if not settings:
        return []
    out: List[str] = []
    if settings.get("ruleset_version") != rules["version"]:
        out.append(f"settings were checked against rules {settings.get('ruleset_version')}, but the rules are {rules['version']}; "
                   "read what changed, then update ruleset_version")
    homes = settings.get("homes") or {}
    kinds = [k["id"] for k in rules["records"]["kinds"]]
    out += [f"settings: homes says nothing about \"{k}\"" for k in kinds if not homes.get(k)]
    out += [f"settings: homes names \"{k}\", which the rules don't have" for k in homes if k not in kinds]
    where = settings.get("routing_map")
    if where:
        try:
            text = (root / where).read_text(encoding="utf-8")
        except OSError:
            out.append(f"settings: routing_map {where} doesn't exist")
        else:
            out += [f"{where}: doesn't mention {homes[k]}, where the settings put \"{k}\"" for k in kinds if homes.get(k) and homes[k] not in text]
            if "filing-rules" not in text:
                out.append(f"{where}: doesn't point to the filing rules")
    words = settings.get("private_words") or []
    if words:
        pat = re.compile(r"(?<![A-Za-z0-9])(?:" + "|".join(re.escape(w) for w in words) + r")(?![A-Za-z0-9])")
        shared = [rules_dir / rules["files"][k] for k in ("rules", "for_people", "cases")] + [Path(__file__).resolve()]
        for f in shared:
            if f.is_file():
                for n, raw in enumerate(f.read_text(encoding="utf-8").splitlines(), 1):
                    m = pat.search(raw)
                    if m:
                        out.append(f"{f.name}:{n}: has \"{m.group(0)}\"; the shared rules hold nothing personal")
    return out


# ------------------------------------------------------------------ the shared examples

def run_case(case: Dict[str, Any], name: str) -> Any:
    kind = case.get("type")
    if kind == "route":
        return route(case["input"], name)
    if kind == "status":
        return status(case["input"])
    if kind == "backlog":
        items = backlog(case["input"])
        return {"items": [{"title": i["title"], "status": i["status"]} for i in items],
                "problems": [c for i in items for c in i["problems"]]}
    raise CannotRun(f"case {case.get('id')}: no such type {kind!r}")


def run_cases(path: Path, rules: Dict[str, Any]) -> Tuple[int, List[str]]:
    try:
        rows = [json.loads(x) for x in path.read_text(encoding="utf-8").splitlines() if x.strip()]
    except (OSError, ValueError) as e:
        raise CannotRun(f"can't read {path}: {e}") from e
    bad = []
    for c in rows:
        got = run_case(c, rules["backlog_file"]["name"])
        if got != c["expect"]:
            bad.append(f"{c['id']}: expected {json.dumps(c['expect'])}, got {json.dumps(got)} ({c.get('why', '')})")
    ids = [c["id"] for c in rows]
    bad += [f"{i}: the id is used twice" for i in sorted({i for i in ids if ids.count(i) > 1})]
    # The examples and the rules must name the same places and statuses, or one has moved without the other.
    want = {r["id"] for r in rules["work"]["routes"]}
    seen = {c["expect"]["place"] for c in rows if c["type"] == "route"} - {"ask"}
    bad += [f"no example ends at \"{x}\"" for x in sorted(want - seen)] + [f"an example ends at \"{x}\", which the rules don't have" for x in sorted(seen - want)]
    says = {s["id"] for s in rules["statuses"]}
    said = {c["expect"] for c in rows if c["type"] == "status"}
    bad += [f"no example has the status \"{x}\"" for x in sorted(says ^ said)]
    return len(rows), bad


def self_test(rules_dir: Path, rules: Dict[str, Any]) -> int:
    n, bad = run_cases(rules_dir / rules["files"]["cases"], rules)
    example = backlog("\n".join(rules["backlog_file"]["example"]))
    if [(i["status"], i["problems"]) for i in example] != [("open", []), ("finished", [])]:
        bad.append("the rules' own backlog example doesn't pass")
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / "projects" / "kite").mkdir(parents=True)
        (root / "map.md").write_text("memory/ state.md see filing-rules\n", encoding="utf-8")
        kite = root / "projects" / "kite"
        homes = {k["id"]: "memory/" for k in rules["records"]["kinds"]}
        good = {"ruleset_version": rules["version"], "notes_files": ["README.md", "STATE.md"], "projects_dir": "projects", "routing_map": "map.md", "homes": homes}

        def expect(label: str, settings: Dict[str, Any], needle: Optional[str]) -> None:
            found, _ = check(root, rules_dir, rules, settings)
            if (needle is None and found) or (needle is not None and not any(needle in f for f in found)):
                bad.append(f"{label}: expected {needle or 'no problems'}, got {found}")

        (kite / "README.md").write_text("# Kite\n\nWork goes to: Linear, ENG\n", encoding="utf-8")
        expect("a clean workspace", good, None)
        expect("rules moved on", {**good, "ruleset_version": "0.0.1"}, "ruleset_version")
        expect("a missing home", {**good, "homes": {**homes, "fact": ""}}, 'nothing about "fact"')
        expect("a home the map lacks", {**good, "homes": {**homes, "fact": "elsewhere/"}}, "doesn't mention elsewhere/")
        expect("a private word", {**good, "private_words": ["tracker"]}, "nothing personal")
        (kite / "README.md").write_text("Work goes to: Linear, ENG\n- **Work goes to:** Jira\n", encoding="utf-8")
        expect("two lines", good, "keep one")
        (kite / "README.md").write_text("Work goes to: Linear, ENG\n", encoding="utf-8")
        (kite / "STATE.md").write_text("Work goes to: Jira\n", encoding="utf-8")
        expect("two files that disagree", good, "keep one")
        (kite / "STATE.md").unlink()
        (kite / "README.md").write_text("Work goes to:\n", encoding="utf-8")
        expect("an empty line", good, "names no place")
        (kite / "README.md").write_text("# Kite\n", encoding="utf-8")
        (kite / rules["backlog_file"]["name"]).write_text("- [x] Fix it\n", encoding="utf-8")
        expect("ticked with nothing", good, "no link to the result")
    for b in bad:
        print("FAIL " + b)
    print(f"self-test: {'FAIL' if bad else 'ok'} ({n} shared examples)")
    return 1 if bad else 0


def main(argv: List[str]) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    common = argparse.ArgumentParser(add_help=False)
    for a in (ap, common):
        a.add_argument("--rules", default=None if a is ap else argparse.SUPPRESS)
        a.add_argument("--settings", default=None if a is ap else argparse.SUPPRESS)
    ap.add_argument("--self-test", action="store_true")
    sub = ap.add_subparsers(dest="cmd")
    c = sub.add_parser("check", parents=[common])
    c.add_argument("--root")
    ls = sub.add_parser("list", parents=[common])
    ls.add_argument("file")
    ls.add_argument("--json", action="store_true")
    wh = sub.add_parser("where", parents=[common])
    which = wh.add_mutually_exclusive_group(required=True)
    which.add_argument("--project")
    which.add_argument("--workspace", action="store_true")
    wh.add_argument("--repo")
    wh.add_argument("--public", choices=["yes", "no"])
    wh.add_argument("--other-owner", action="store_true", help="the work belongs to an employer or a client")
    cs = sub.add_parser("cases", parents=[common])
    cs.add_argument("file", nargs="?")
    rn = sub.add_parser("render", parents=[common])
    rn.add_argument("--check", action="store_true")
    a = ap.parse_args(argv)
    try:
        rules_dir = find_rules(a.rules)
        rules = load(rules_dir / "filing-rules.json")
        if a.self_test:
            return self_test(rules_dir, rules)
        settings = find_settings(a.settings, rules_dir)
        if a.cmd == "check":
            root = Path(a.root) if a.root else HERE.parent
            problems, summary = check(root, rules_dir, rules, settings)
            for p in problems:
                print("FAIL " + p)
            print(f"filing-check: {len(problems)} problem(s) · {summary}")
            return 1 if problems else 0
        if a.cmd == "list":
            items = backlog(Path(a.file).read_text(encoding="utf-8"))
            if a.json:
                print(json.dumps(items, indent=2, ensure_ascii=False))
            says = {s["id"]: s["says"] for s in rules["statuses"]}
            for i in [] if a.json else items:
                print(f"{says[i['status']]}: {i['title']}" + "".join(f"\n  {PROBLEMS[c]}" for c in i["problems"]))
            return 1 if any(i["problems"] for i in items) else 0
        if a.cmd == "where":
            line = None
            if a.project:
                if not Path(a.project).is_dir():
                    raise CannotRun(f"{a.project} isn't a folder")
                texts = [Path(a.project) / n for n in notes_files(settings)]
                lines = [x for t in texts if t.is_file() for x in work_lines(t.read_text(encoding="utf-8"))]
                line = lines[0][1] if lines else None
            r = route({"about": "workspace" if a.workspace else "project", "line": line, "repo": a.repo,
                       "repo_public": {"yes": True, "no": False}.get(a.public), "owner": "other" if a.other_owner else "own",
                       "workspace_work": settings.get("workspace_work")}, rules["backlog_file"]["name"])
            print("Ask the person: nothing says where this owner's work goes." if r["place"] == "ask" else f"It goes to: {r['target']}")
            if r["leave_private_out"]:
                print("That place is public, or might be. Leave private details out.")
            return 0
        if a.cmd == "cases":
            n, bad = run_cases(Path(a.file) if a.file else rules_dir / rules["files"]["cases"], rules)
            for b in bad:
                print("FAIL " + b)
            print(f"{n - len(bad) if len(bad) <= n else 0} of {n} examples pass")
            return 1 if bad else 0
        if a.cmd == "render":
            page, text = rules_dir / rules["files"]["for_people"], render(rules)
            if a.check:
                same = page.is_file() and page.read_text(encoding="utf-8") == text
                print("filing-rules.md is current" if same else "filing-rules.md is out of date; run: filing-check.py render")
                return 0 if same else 1
            page.write_text(text, encoding="utf-8")
            print(f"wrote {page.name}")
            return 0
        ap.print_help()
        return 2
    except (CannotRun, OSError, KeyError) as e:
        print(f"filing-check: could not run: {e}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
