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
  skills-ref   the official skills validator. Skipped unless `skills-ref` is on PATH: installing
               it is a download, which needs Sean's OK (the Stage 0 run agreed on 308 of 308).

A finding only the validators make is a miss, unless a documented difference explains it
(STAGE-1.md item 5): a file inside a nested repository (D86), or a file tracked despite a
.gitignore rule, which the index doesn't read.

Usage: python3 scripts/e1-parity.py <workspace-or-snapshot> <sy-binary> <layout.json>
                                    [--evidence FILE] [--json FILE]
Prints counts only: a snapshot's paths can name private projects. --evidence writes every
difference, with paths, to a local file; --json writes the counts for the scorecard.
Exits 1 when a validator finding is missed and not explained.
"""
import importlib.util
import json
import shutil
import subprocess
import sys
import tempfile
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


def working_copy(src, tmp):
    """A writable git copy: a clone of a repository, or a committed copy of a snapshot."""
    ws = tmp / "ws"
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


def skills_ref_part(ws):
    exe = shutil.which("skills-ref")
    if not exe:
        return None
    py = set()
    for d in sorted((ws / "03-skills").iterdir()):
        if (d / "SKILL.md").exists():
            out = run([exe, "validate", str(d)])
            if out.returncode:
                text = out.stdout + out.stderr
                kind = "description-length" if "1024" in text else "spec"
                py.add((f"skills.{kind}", f"03-skills/{d.name}/SKILL.md", ""))
    return py


def explain(key, nested, ignored):
    path = key[1]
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
    for flag in ("--evidence", "--json"):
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
        py = skills_ref_part(ws)
        if py is None:
            parts["skills-ref"] = {"skipped": "skills-ref isn't installed; installing it needs Sean's OK"}
        else:
            rs = {(i["check"], n, "") for i in report["issues"]
                  if i["check"] in ("skills.spec", "skills.description-length") for n in i["nodes"]}
            parts["skills-ref"] = compare("skills-ref", py, rs, nested, ignored, evidence)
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
            print(f"  {name:20} skipped: {p['skipped']}")
        else:
            print(f"  {name:20} validators {p['validators']:4}  sy {p['sy']:4}  shared {p['shared']:4}"
                  f"  explained {p['explained']:3}  missed {p['missed']:3}  only sy {p['only_sy']:3}"
                  + (f"  ({p['runs']} tool runs)" if "runs" in p else ""))
    print(f"E1: {found} of {total['validators']} validator findings found or explained "
          f"({result['found_pct']}%), {total['missed']} missed. {'PASS' if result['pass'] else 'FAIL'}")
    if "--evidence" in opts:
        Path(opts["--evidence"]).write_text(json.dumps(evidence, indent=2) + "\n")
    if "--json" in opts:
        Path(opts["--json"]).write_text(json.dumps(result, indent=2) + "\n")
    return 0 if result["pass"] else 1


if __name__ == "__main__":
    sys.exit(main())
