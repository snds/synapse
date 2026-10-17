#!/usr/bin/env python3
"""Exit test E1, validator parity: today's validators and `sy check` on the same copy of a
workspace, their findings normalized to (check, file, detail) keys and compared.

Parts:
  frontmatter  scripts/standards-lint.py's portability rules vs `frontmatter.portable`
  integrity    09-tools/validate-integrity.py and validate-links.py vs the ported rules, on the
               copy as it is, then again with planted defects (scripts/integrity-parity.py)
  frontmatter (planted)  the frontmatter part again, after planting one of each portability
               defect: yes/no, base 60, octal, an unquoted version and wikilink, a tab, a
               duplicate key
  tools        each checking tool's read-only `check` run, run directly, vs `sy check --tools`
  skills-ref (as found)   the official skills validator (`skills-ref`, Stage 0 item 3) against
               `sy check`'s skill rules, file by file. A `workspace.json` with a model version turns
               on per-file reporting, since before migration those rules are grouped (D88).
  skills-ref (D51 layout) the same on copies converted to the D51 layout (custom fields under
               `metadata` as text, no `aliases`), because the validator stops at the first fatal
               problem. This is the Stage 0 method.
  skills-ref (planted)    the D51 copy again, after planting one of each name, description and
               compatibility defect the validator knows.
               Both are skipped when the validator isn't found: --skills-ref, or `skills-ref` on PATH.

A finding only the validators make is a miss, unless a documented difference explains it
(STAGE-1.md item 5): a file inside a nested repository (D86), a file tracked despite a
.gitignore rule, which the index doesn't read, or `aliases` at a skill's top level (D52).

Usage: python3 scripts/e1-parity.py <workspace-or-snapshot> <sy-binary> <layout.json>
                                    [--skills-ref EXE] [--evidence FILE] [--json FILE]
Prints counts only: a snapshot's paths can name private projects. --evidence writes every
difference, with paths, to a local file; --json writes the counts for the scorecard.
Exits 1 when a validator finding is missed and not explained.
"""
import importlib.util
import json
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
PORTABLE_RULES = ["yaml11-bool", "yaml11-base60", "yaml11-octal", "unquoted-version",
                  "unquoted-wikilink", "tab-indent", "duplicate-key"]


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, REPO / "scripts" / file)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


integrity = load("integrity_parity", "integrity-parity.py")


def run(cmd, cwd=None, timeout=None):
    return subprocess.run(cmd, cwd=cwd, capture_output=True, text=True, timeout=timeout)


def working_copy(src, tmp, name="ws"):
    """A writable git copy: a clone of a repository, or a committed copy of a snapshot."""
    ws = tmp / name
    if (src / ".git").exists():
        out = run(["git", "clone", "-q", "--local", str(src), str(ws)])
        if out.returncode:
            sys.exit(out.stderr)
        return ws
    shutil.copytree(src, ws, symlinks=True)
    for p in [ws, *ws.rglob("*")]:
        if not p.is_symlink():
            p.chmod(p.stat().st_mode | 0o200)
    for args in (["init", "-q"], ["add", "-A"],
                 ["-c", "core.hooksPath=/dev/null", "-c", "user.name=e1",
                  "-c", "user.email=e1@example.invalid", "commit", "-qm", "snapshot"]):
        out = run(["git", "-C", str(ws), *args])
        if out.returncode:
            sys.exit(f"git {args[0]}: {out.stderr}")
    return ws


def sy_check(ws, sy, layout, db, *extra):
    out = run([sy, "check", str(ws), "--layout", layout, "--db", db, "--json", *extra])
    try:
        return json.loads(out.stdout)
    except json.JSONDecodeError:
        sys.exit(f"sy check gave no report: {out.stderr.strip()}")


def frontmatter_part(ws, report, tmp):
    lint_out = tmp / "lint.json"
    out = run([sys.executable, str(REPO / "scripts" / "standards-lint.py"), str(ws), "--out", str(lint_out)])
    if out.returncode not in (0, 1) or not lint_out.exists():
        sys.exit(f"standards-lint.py failed: {out.stderr.strip()}")
    lint = json.loads(lint_out.read_text())
    py = {("frontmatter.portable", p, "") for r in PORTABLE_RULES for p in lint["files"].get(r, [])}
    sy = {("frontmatter.portable", n, "") for i in report["issues"]
          if i["check"] == "frontmatter.portable" for n in i["nodes"]}
    return py, sy


def plant_frontmatter(ws):
    """One of each portability defect, in the frontmatter of authored notes chosen at run time."""
    tracked = run(["git", "-C", str(ws), "ls-files"]).stdout.splitlines()
    notes = [p for p in sorted(tracked) if p.endswith(".md") and not p.startswith(("_archive/", ".obsidian/"))
             and (ws / p).read_bytes().startswith(b"---\n")]
    defects = ["draft_e1: yes", "at_e1: 1:30", "mode_e1: 0755", "version_e1: 1.10",
               "related_e1: [[e1-note]]", "list_e1:\n\t- tabbed", None]
    for path, line in zip(notes[::max(1, len(notes) // 8)], defects):
        f = ws / path
        text = f.read_text(encoding="utf-8")
        if line is None:  # a duplicate key: the block's first key, written again
            first = text.split("\n")[1]
            line = first if ":" in first else "dup_e1: a\ndup_e1: b"
        f.write_text(text.replace("---\n", f"---\n{line}\n", 1), encoding="utf-8")


def tool_runs(ws):
    """Each checking tool's `check` run (or its default), as `sy check --tools` picks it: one that
    implements checks, reads only, stays offline and needs no input. Built here independently."""
    tracked = run(["git", "-C", str(ws), "ls-files"]).stdout.splitlines()
    for rel in sorted(p for p in tracked if p.endswith(".tool.json") or p.endswith("/tool.json") or p == "tool.json"):
        try:
            m = json.loads((ws / rel).read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError):
            continue
        if not m.get("implements") or m.get("language") != "python":
            continue
        runs = m.get("run") or {}
        name = "check" if "check" in runs else "default"
        spec = runs.get(name, [] if not runs else None)
        if spec is None:
            continue
        args = spec if isinstance(spec, list) else spec.get("args", [])
        full = spec if isinstance(spec, dict) else {}
        if full.get("safety", m.get("safety")) != "read-only" or full.get("network", m.get("network")):
            continue
        if any("{" in a for a in args):
            continue
        entry = str(Path(rel).parent / m["entry"]) if "/" in rel else m["entry"]
        yield m["name"], name, [sys.executable, entry, *args], full.get("output", m.get("output")), full.get("timeout_s", m.get("timeout_s", 120))


def tools_part(ws, report):
    py = set()
    ran = 0
    for name, run_name, argv, output, timeout in tool_runs(ws):
        ran += 1
        try:
            out = run(argv, cwd=ws, timeout=timeout)
            passed = out.returncode == 0
            if passed and output == "json":
                try:
                    json.loads(out.stdout)
                except json.JSONDecodeError:
                    passed = False
        except subprocess.TimeoutExpired:
            passed = False
        if not passed:
            py.add(("tools", name, run_name))
    sy = set()
    for i in report["issues"]:
        s = i["summary"]
        if s.startswith("`") and "` run `" in s and "failed" in s:
            name = s[1:s.index("`", 1)]
            run_name = s.split("` run `", 1)[1].split("`", 1)[0]
            sy.add(("tools", name, run_name))
    return py, sy, ran


# The validator's messages and sy's, by the rule they report: (text in the message, check, kind).
SKILL_RULES = [
    ("Invalid YAML", "skills.spec", "yaml"),
    ("Inline lists", "skills.spec", "yaml"),
    ("no YAML reader accepts", "skills.spec", "yaml"),
    ("must be a YAML mapping", "skills.spec", "not-mapping"),
    ("must start with YAML frontmatter", "skills.spec", "no-frontmatter"),
    ("Description exceeds", "skills.description-length", ""),
    ("The description is", "skills.description-length", ""),
    ("must match skill name", "skills.spec", "name-dir"),
    ("must be lowercase", "skills.spec", "name-case"),
    ("start or end with a hyphen", "skills.spec", "name-hyphen-end"),
    ("consecutive hyphens", "skills.spec", "name-hyphens"),
    ("invalid characters", "skills.spec", "name-chars"),
    ("Missing required field in frontmatter: name", "skills.spec", "missing-name"),
    ("Missing required field in frontmatter: description", "skills.spec", "missing-description"),
    ("'name' must be a non-empty", "skills.spec", "empty-name"),
    ("'description' must be a non-empty", "skills.spec", "empty-description"),
    ("ompatibility", "skills.spec", "compatibility"),
]


def skill_keys(path, msg):
    """The (check, file, kind) keys one message reports. Unknown wording is kept, so it shows."""
    keys = set()
    if "Skill name" in msg and "exceeds" in msg:
        keys.add(("skills.spec", path, "name-length"))
    if "Unexpected" in msg:
        # The fields it names, before the sentence that lists the allowed ones.
        listed = re.split(r"[:.]", msg.split("fields", 1)[1], maxsplit=2)[1] if ":" in msg else ""
        names = {f.strip(" '\"[]") for f in listed.split(",")} - {"", "aliases"}
        return {("skills.spec", path, "fields" if names else "aliases-only")}
    for text, check, kind in SKILL_RULES:
        if text in msg:
            keys.add((check, path, kind))
    return keys or {("skills.spec", path, "other: " + msg[:80])}


def as_text(v):
    if isinstance(v, str):
        return v
    if isinstance(v, list):
        return ", ".join(as_text(x) for x in v)
    return "" if v is None else json.dumps(v, ensure_ascii=False)


def to_d51(text, fm):
    """The D51 layout (Stage 0 item 3): the spec's own fields at the top, every custom field under
    `metadata` as text, lists as comma-separated text, and no `aliases`."""
    t = text.lstrip("﻿")
    nl = "\r\n" if t.startswith("---\r\n") else "\n"
    lines = t.split(nl)
    close = next(i for i in range(1, len(lines)) if lines[i].rstrip() == "---")
    body = nl.join(lines[close + 1:])
    allowed = ("name", "description", "license", "compatibility", "allowed-tools")
    out = ["---"] + [f"{k}: {json.dumps(as_text(fm[k]), ensure_ascii=False)}" for k in allowed if k in fm]
    meta = {k: as_text(v) for k, v in (fm.get("metadata") or {}).items()} if isinstance(fm.get("metadata"), dict) else {}
    meta.update({k: as_text(v) for k, v in fm.items() if k not in allowed and k not in ("metadata", "aliases")})
    if meta:
        out.append("metadata:")
        out += [f"  {json.dumps(k)}: {json.dumps(v, ensure_ascii=False)}" for k, v in meta.items()]
    return nl.join(out + ["---", body])


# One of each defect the validator knows, as a change to a D51 frontmatter block.
SKILL_PLANTS = [
    lambda t: re.sub(r'(?m)^name: ".*"$', 'name: "Upper-Case"', t, count=1),
    lambda t: re.sub(r'(?m)^name: ".*"$', 'name: "double--hyphen"', t, count=1),
    lambda t: re.sub(r'(?m)^name: ".*"$', 'name: "-leading"', t, count=1),
    lambda t: re.sub(r'(?m)^name: ".*"$', 'name: "bad_char"', t, count=1),
    lambda t: re.sub(r'(?m)^name: ".*"$', 'name: "' + "a" * 70 + '"', t, count=1),
    lambda t: re.sub(r'(?m)^name: ".*"$', 'name: "another-folder"', t, count=1),
    lambda t: re.sub(r'(?m)^description: .*\n', "", t, count=1),
    lambda t: re.sub(r'(?m)^description: .*$', 'description: ""', t, count=1),
    lambda t: t.replace("\n---\n", '\ncompatibility: "' + "x" * 600 + '"\n---\n', 1),
]


def skills_ref_stage(src, sy, layout, tmp, exe, d51, plant=False):
    """One validator stage: the validator and `sy check` (per file, as if migrated) on one copy."""
    name = "skills-planted" if plant else "skills-d51" if d51 else "skills-found"
    ws = working_copy(src, tmp, name)
    (ws / "workspace.json").write_text('{"model_version": "1.0"}\n')
    db = tmp / f"{name}.sqlite"
    out = run([sy, "index", str(ws), "--layout", layout, "--db", str(db)])
    if out.returncode:
        sys.exit(f"sy index: {out.stderr.strip()}")
    con = sqlite3.connect(db)
    skills = {p: json.loads(fm) if fm else None for p, fm in
              con.execute("SELECT path, frontmatter FROM files WHERE node_type = 'skill'")}
    con.close()
    if d51:
        for path, fm in skills.items():
            if isinstance(fm, dict):
                f = ws / path
                try:
                    f.write_text(to_d51(f.read_text(encoding="utf-8"), fm), encoding="utf-8")
                except StopIteration:
                    pass  # no closing `---`: left as it is
    if plant:
        chosen = sorted(p for p, fm in skills.items() if isinstance(fm, dict))
        for path, change in zip(chosen[::max(1, len(chosen) // len(SKILL_PLANTS))], SKILL_PLANTS):
            f = ws / path
            f.write_text(change(f.read_text(encoding="utf-8")), encoding="utf-8")
    report = sy_check(ws, sy, layout, str(db))

    def validate(path):
        res = run([exe, "validate", str((ws / path).parent)])
        if res.returncode == 0:
            return set()
        msgs = [l[4:] for l in (res.stdout + res.stderr).splitlines() if l.startswith("  - ")]
        return set().union(*(skill_keys(path, m) for m in msgs)) if msgs else {("skills.spec", path, "other: no message")}

    with ThreadPoolExecutor(max_workers=8) as pool:
        py = set().union(set(), *pool.map(validate, sorted(skills)))
    rs = set()
    for i in report["issues"]:
        path = i["nodes"][0]
        if path not in skills or i["check"] not in ("skills.spec", "skills.description-length", "structure.schema"):
            continue
        if i["check"] == "structure.schema" and "no YAML reader accepts" not in i["summary"]:
            continue  # the model's own schemas, not the validator's rules
        rs |= skill_keys(path, i["summary"])
    return py, rs, len(skills)


def explain(key, nested, ignored):
    path = key[1]
    if key[2] == "aliases-only":
        return "`aliases` stays at a skill's top level inside the workspace (D52)"
    if any(path == n or path.startswith(n.rstrip("/") + "/") for n in nested):
        return "inside a nested repository, a separate project (D86)"
    if path in ignored:
        return "tracked despite a .gitignore rule, so not indexed"
    return None


def compare(name, py, sy, nested, ignored, evidence):
    missed = sorted(py - sy)
    explained = [(k, explain(k, nested, ignored)) for k in missed]
    unexplained = [k for k, why in explained if not why]
    evidence[name] = {
        "only_validators": [[*k, why or "UNEXPLAINED"] for k, why in explained],
        "only_sy": [list(k) for k in sorted(sy - py)],
    }
    return {"validators": len(py), "sy": len(sy), "shared": len(py & sy),
            "explained": len(missed) - len(unexplained), "missed": len(unexplained),
            "only_sy": len(sy - py)}


def main():
    argv = sys.argv[1:]
    opts = {}
    for flag in ("--evidence", "--json", "--skills-ref"):
        if flag in argv:
            i = argv.index(flag)
            opts[flag] = argv[i + 1]
            del argv[i:i + 2]
    if len(argv) != 3:
        sys.exit(__doc__)
    src, sy, layout = Path(argv[0]).resolve(), str(Path(argv[1]).resolve()), str(Path(argv[2]).resolve())
    evidence, parts = {}, {}
    with tempfile.TemporaryDirectory(prefix="sy-e1-") as tmp:
        tmp = Path(tmp)
        ws = working_copy(src, tmp)
        report = sy_check(ws, sy, layout, str(tmp / "a.sqlite"), "--tools")
        nested = [n for i in report["issues"] if i["check"] == "coverage.should-move" for n in i["nodes"]]
        tracked = run(["git", "-C", str(ws), "ls-files"]).stdout.splitlines()
        ignored = set(subprocess.run(
            ["git", "-C", str(ws), "check-ignore", "--no-index", "--stdin"],
            input="\n".join(tracked), capture_output=True, text=True).stdout.splitlines())

        py, rs = frontmatter_part(ws, report, tmp)
        parts["frontmatter"] = compare("frontmatter", py, rs, nested, ignored, evidence)
        py, rs, ran = tools_part(ws, report)
        parts["tools"] = compare("tools", py, rs, nested, ignored, evidence) | {"runs": ran}
        exe = opts.get("--skills-ref") or shutil.which("skills-ref")
        for d51, plant, label in ((False, False, "skills-ref (as found)"),
                                  (True, False, "skills-ref (D51 layout)"),
                                  (True, True, "skills-ref (planted)")):
            if not exe:
                parts[label] = {"skipped": "skills-ref isn't installed"}
                continue
            py, rs, n = skills_ref_stage(src, sy, layout, tmp, exe, d51, plant)
            parts[label] = compare(label, py, rs, nested, ignored, evidence) | {"skills": n}
        py = integrity.python_findings(ws)
        rs = integrity.sy_findings(ws, sy, layout, str(tmp / "b.sqlite"))
        parts["integrity"] = compare("integrity", py, rs, nested, ignored, evidence)
        integrity.plant(ws)
        py = integrity.python_findings(ws)
        rs = integrity.sy_findings(ws, sy, layout, str(tmp / "c.sqlite"))
        parts["integrity (planted)"] = compare("integrity (planted)", py, rs, nested, ignored, evidence)
        plant_frontmatter(ws)
        py, rs = frontmatter_part(ws, sy_check(ws, sy, layout, str(tmp / "d.sqlite")), tmp)
        parts["frontmatter (planted)"] = compare("frontmatter (planted)", py, rs, nested, ignored, evidence)

    ran = [p for p in parts.values() if "skipped" not in p]
    total = {k: sum(p[k] for p in ran) for k in ("validators", "sy", "shared", "explained", "missed", "only_sy")}
    found = total["shared"] + total["explained"]
    result = {"parts": parts, "total": total,
              "found_pct": round(100 * found / total["validators"], 2) if total["validators"] else 100.0,
              "pass": total["missed"] == 0}
    for name, p in parts.items():
        if "skipped" in p:
            print(f"  {name:24} skipped: {p['skipped']}")
        else:
            print(f"  {name:24} validators {p['validators']:4}  sy {p['sy']:4}  shared {p['shared']:4}"
                  f"  explained {p['explained']:3}  missed {p['missed']:3}  only sy {p['only_sy']:3}"
                  + (f"  ({p['runs']} tool runs)" if "runs" in p else "")
                  + (f"  ({p['skills']} skills)" if "skills" in p else ""))
    print(f"E1: {found} of {total['validators']} validator findings found or explained "
          f"({result['found_pct']}%), {total['missed']} missed. {'PASS' if result['pass'] else 'FAIL'}")
    if "--evidence" in opts:
        Path(opts["--evidence"]).write_text(json.dumps(evidence, indent=2) + "\n")
    if "--json" in opts:
        Path(opts["--json"]).write_text(json.dumps(result, indent=2) + "\n")
    return 0 if result["pass"] else 1


if __name__ == "__main__":
    sys.exit(main())
