#!/usr/bin/env python3
"""Exit test E1, for the link and integrity rules: plant defects in a throwaway clone of a
workspace, run today's validators and `sy check` on it, and compare their findings one for one.

Today's validators: 09-tools/validate-integrity.py and 09-tools/validate-links.py, run from the
clone itself. Planted defects (each chosen from the clone at run time, so nothing personal is
written here):
  - a renamed note that other files link to (dangling wikilinks, wherever they are)
  - a wikilink to a missing note, plus the same link in a code fence and inline code (ignored)
  - `superseded_by` on a live note, pointing at a missing file
  - an unfilled scaffold token and a stub-marker line in authored files
  - a thin skill description, and a skill whose name differs from its folder
  - a `## Related` block with a dangling target, a one-sided peer relation, and a design spoke
    with no foundation

Usage: python3 scripts/integrity-parity.py <workspace> <sy-binary> <layout.json>
Prints counts and differences (paths only). Exits 1 when the findings differ.
"""
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

WIKILINK = re.compile(r"\[\[([^\]|#]+?)(?:[|#][^\]]*)?\]\]")


def run(cmd, cwd=None):
    return subprocess.run(cmd, cwd=cwd, capture_output=True, text=True)


def git(ws, *args):
    out = run(["git", "-C", str(ws), *args])
    if out.returncode:
        sys.exit(f"git {' '.join(args)}: {out.stderr}")
    return out.stdout


def edit(path, change):
    text = path.read_text(encoding="utf-8")
    path.write_text(change(text), encoding="utf-8")


def plant(ws):
    tracked = git(ws, "ls-files").splitlines()
    md = sorted(p for p in tracked if p.endswith(".md") and not p.startswith("_archive/"))
    skills = sorted(p for p in tracked if re.fullmatch(r"03-skills/[^/]+/SKILL\.md", p))
    frameworks = sorted(p for p in md if p.startswith("01-frameworks/"))
    refs = sorted(p for p in md if p.startswith("02-shared-references/") and p.count("/") == 1)
    knowledge = sorted(p for p in md if p.startswith("08-knowledge/") and p.count("/") == 2)

    # A note that other files link to by name: rename it.
    counts = {}
    for p in md:
        for t in WIKILINK.findall((ws / p).read_text(encoding="utf-8", errors="replace")):
            counts[t.strip()] = counts.get(t.strip(), 0) + 1
    stems = {Path(p).stem: p for p in knowledge}
    linked = sorted((n, t) for t, n in counts.items() if t in stems)
    target = stems[linked[-1][1]]
    git(ws, "mv", target, target.replace(".md", "-moved.md"))

    edit(ws / frameworks[0], lambda t: t + "\nSee [[no-such-note-e1]].\n```\n[[fenced-e1]]\n```\nAnd `[[inline-e1]]`.\n")
    edit(ws / knowledge[0], lambda t: t.replace("---\n", "---\nsuperseded_by: \"[[missing-replacement-e1]]\"\n", 1))
    edit(ws / skills[0], lambda t: t + "\nUse <parent-hub> here.\n")
    edit(ws / refs[0], lambda t: t + "\nTODO\n")
    edit(ws / skills[1], lambda t: re.sub(r"(?m)^description:.*(\n[ \t]+.*)*", "description: Too short.", t, count=1))
    edit(ws / skills[2], lambda t: re.sub(r"(?m)^name:.*$", "name: not-the-folder-e1", t, count=1))
    a, b = skills[3].split("/")[1], skills[4].split("/")[1]
    edit(ws / skills[3], lambda t: t + f"\n## Related\n- peer ↔ [[{b}]]\n- foundation → [[missing-skill-e1]]\n")
    # A design spoke whose Related block (the only one read) reaches no foundation. Its old
    # block is renamed so the planted one is read; links that relied on it also break.
    spoke = next(p for p in skills if p.split("/")[1].startswith("uid-"))
    edit(ws / spoke, lambda t: re.sub(r"(?m)^##\s+Related\s*$", "## Related (earlier)", t))
    edit(ws / spoke, lambda t: t + f"\n## Related\n- peer ↔ [[{a}]]\n")
    git(ws, "add", "-A")
    git(ws, "-c", "core.hooksPath=/dev/null", "-c", "user.name=e1", "-c", "user.email=e1@example.invalid", "commit", "-qm", "planted defects")


def python_findings(ws):
    keys = set()
    for tool in ("validate-integrity.py", "validate-links.py"):
        out = run([sys.executable, str(ws / "09-tools" / tool)], cwd=ws)
        for line in out.stderr.splitlines():
            line = line.strip()
            if not line.startswith(("✗", "⚠")):
                continue
            body = line[1:].strip()
            if tool == "validate-links.py":
                name, msg = body.split(": ", 1)
                path = f"03-skills/{name}/SKILL.md"
                m = re.search(r"\[\[([^\]]+)\]\]", msg)
                if "dangling" in msg:
                    keys.add(("links.resolve", path, m.group(1)))
                elif "not reciprocated" in msg:
                    keys.add(("links.reciprocal", path, m.group(1)))
                elif "reaches no foundation" in msg:
                    keys.add(("skills.foundation-link", path, ""))
                else:
                    keys.add(("unmapped", path, msg))
                continue
            path, msg = body.split(": ", 1)
            if msg.startswith("dangling wikilink"):
                keys.add(("links.resolve", path, re.search(r"\[\[(.+)\]\]", msg).group(1)))
            elif "!= dir" in msg:
                keys.add(("skills.spec", path, "name"))
            elif "is not under _archive" in msg:
                keys.add(("lifecycle.superseded", path, "live"))
            elif "superseded_by target" in msg:
                keys.add(("lifecycle.superseded", path, "target"))
            elif "scaffold token" in msg:
                keys.add(("quality.scaffold", path, ""))
            elif "stub-marker" in msg:
                keys.add(("quality.stub-marker", path, ""))
            elif "thin/empty description" in msg:
                keys.add(("skills.thin-description", path, ""))
            else:
                keys.add(("unmapped", path, msg))
    return keys


def sy_findings(ws, sy, layout, db):
    out = run([sy, "check", str(ws), "--layout", layout, "--db", db, "--json"])
    report = json.loads(out.stdout)
    keys = set()
    rules = {"links.resolve", "links.reciprocal", "lifecycle.superseded", "quality.scaffold",
             "quality.stub-marker", "skills.thin-description", "skills.foundation-link"}
    for i in report["issues"]:
        path, summary = i["nodes"][0], i["summary"]
        if i["check"] == "skills.spec" and "must match skill name" in summary:
            keys.add(("skills.spec", path, "name"))
        elif i["check"] == "links.resolve" and summary.startswith("The ") and "skill `" in summary:
            continue  # build-registry's rule; not part of these two tools
        elif i["check"] in ("links.resolve", "links.reciprocal"):
            keys.add((i["check"], path, re.search(r"\[\[([^\]]+)\]\]", summary).group(1)))
        elif i["check"] == "lifecycle.superseded":
            keys.add((i["check"], path, "target" if "target" in summary else "live"))
        elif i["check"] in rules:
            keys.add((i["check"], path, ""))
    return keys


def main(workspace, sy, layout):
    with tempfile.TemporaryDirectory(prefix="sy-e1-") as tmp:
        ws = Path(tmp) / "ws"
        git(Path(workspace), "rev-parse", "HEAD")
        out = run(["git", "clone", "-q", "--local", str(workspace), str(ws)])
        if out.returncode:
            sys.exit(out.stderr)
        before_py, before_sy = python_findings(ws), sy_findings(ws, sy, layout, str(Path(tmp) / "a.sqlite"))
        plant(ws)
        py, rs = python_findings(ws), sy_findings(ws, sy, layout, str(Path(tmp) / "b.sqlite"))
    print(f"before planting: python {len(before_py)}, sy {len(before_sy)}")
    print(f"after planting:  python {len(py)}, sy {len(rs)}, shared {len(py & rs)}")
    by_rule = {}
    for k in py | rs:
        by_rule.setdefault(k[0], [0, 0])
        by_rule[k[0]][0] += k in py
        by_rule[k[0]][1] += k in rs
    for rule, (p, r) in sorted(by_rule.items()):
        print(f"  {rule:26} python {p:3}  sy {r:3}")
    for k in sorted(py - rs):
        print("  only python:", k)
    for k in sorted(rs - py):
        print("  only sy:    ", k)
    return 0 if py == rs and before_py == before_sy else 1


if __name__ == "__main__":
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    sys.exit(main(*sys.argv[1:]))
