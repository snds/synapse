#!/usr/bin/env python3
"""Build corpus T2 (Stage 3 item 8): one generated workspace per profile in
corpus/t2/profiles.json (D104), made by wsx, Create's spec and test oracle until parity (D101).

For each profile, in a temporary folder: `wsx init`, `wsx profile set`, `wsx skill add` for each
skill, `wsx project new` for each project, the person's knowledge notes written as theirs, then
`wsx emit all` and `wsx wire`. The workspace keeps wsx's CLI copy (`.wsx/wsxlib/`), which its
own router (`09-tools/skill-loadset.py`) runs; git stores the identical copies once. The result
replaces corpus/t2/<id>/, with
expected.json beside it: what the profile asked for, which tests check the workspace (and every
import of it) against.

wsx is deterministic, so a rebuild changes only what a profile or wsx changed.

wsx is archived in the private workspace (D293): _archive/2026-12-30-bootstrap-generator/.

Usage: python3 scripts/build-t2.py --wsx <path to wsx's generator/bin/wsx> [--only <id>]
"""
import argparse
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
T2 = REPO / "corpus" / "t2"
AS_OF = "2026-10-18"

# What wsx's own output gets wrong, the same in every profile. Each is a fix-back for wsx; the
# tests fail on anything new, and say when one of these goes away.
KNOWN_ISSUES = [
    # The conventions template shows example `relations:` wikilinks in an indented code block;
    # the workspace validator's rules (and the engine's port of them, E1) skip only fenced and
    # inline code, so they read as five dangling links.
    "links.resolve 06-context/conventions.md",
]
WSX_FINDINGS = [
    "03-skills/skills.registry.json carries a 'generated' clock time, so a rebuild changes it even when nothing else did (wsx promises byte-identical output).",
]


def wsx(cli, args, cwd):
    r = subprocess.run([sys.executable, str(cli), *args], cwd=cwd, capture_output=True, text=True)
    if r.returncode != 0:
        raise SystemExit(f"wsx {' '.join(args)} failed in {cwd}:\n{r.stdout}\n{r.stderr}")
    return r.stdout


def note(k):
    triggers = [t.strip() for t in k["triggers"].split(",")]
    return (
        "---\n"
        f"title: {k['title']}\n"
        f"triggers: [{', '.join(triggers)}]\n"
        "---\n\n"
        f"# {k['title']}\n\n"
        "## For future agent\n\n"
        f"- **TL;DR:** {k['body']}\n"
        f"- **As of:** {AS_OF} (dated)\n\n"
        f"Triggers: {', '.join(f'`{t}`' for t in triggers)}\n"
    )


def build(cli, p):
    with tempfile.TemporaryDirectory() as tmp:
        ws = Path(tmp) / p["id"]
        wsx(cli, ["init", str(ws), "--name", p["name"], "--handle", p["handle"], "--no-git"], tmp)
        pairs = [f"{k}={v}" for k, v in p["set"].items()]
        if pairs:
            wsx(cli, ["profile", "set", *pairs], ws)
        for s in p["skills"]:
            args = ["skill", "add", s["name"], "--desc", s["desc"], "--triggers", s["triggers"], "--kind", s["kind"], "--level", s["level"]]
            if s.get("hub"):
                args += ["--hub", s["hub"]]
            if s.get("seniority"):
                args += ["--seniority", s["seniority"]]
            wsx(cli, args, ws)
        for name in p["projects"]:
            wsx(cli, ["project", "new", name], ws)
        for k in p["knowledge"]:
            f = ws / "08-knowledge" / k["path"]
            f.parent.mkdir(parents=True, exist_ok=True)
            f.write_text(note(k))
        wsx(cli, ["emit", "all"], ws)
        wsx(cli, ["wire"], ws)
        for junk in ws.rglob("__pycache__"):
            shutil.rmtree(junk, ignore_errors=True)
        dest = T2 / p["id"]
        if dest.exists():
            shutil.rmtree(dest)
        shutil.copytree(ws, dest, symlinks=True)
    # The corpus is the workspace as git keeps it: what its own .gitignore leaves local (the
    # walled personal file, wsx's run record) goes, so the folder here and a checkout match.
    ignored = subprocess.run(["git", "-C", str(REPO), "ls-files", "--others", "--ignored", "--exclude-standard", "-z", "--", str(dest)],
                             capture_output=True, text=True, check=True).stdout.split("\0")
    for rel in filter(None, ignored):
        (REPO / rel).unlink()
    expected = {
        "profile": p["id"],
        "dialect": "wsx",
        "skills": [s["name"] for s in p["skills"]],
        "hubs": sorted({s.get("hub") or s["name"] for s in p["skills"]}),
        "projects": p["projects"],
        "knowledge": [f"08-knowledge/{k['path']}" for k in p["knowledge"]],
        # Each skill's first trigger should load it.
        "routes": [{"request": s["triggers"].split(",")[0].strip(), "loads": s["name"]} for s in p["skills"]],
        "known_issues": KNOWN_ISSUES,
        "wsx_findings": WSX_FINDINGS,
    }
    (T2 / f"{p['id']}.expected.json").write_text(json.dumps(expected, indent=2) + "\n")
    return dest


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--wsx", required=True, help="wsx's generator/bin/wsx")
    ap.add_argument("--only", help="build one profile")
    a = ap.parse_args()
    cli = Path(a.wsx).resolve()
    if not cli.is_file():
        raise SystemExit(f"no wsx at {cli}")
    profiles = json.loads((T2 / "profiles.json").read_text())["profiles"]
    for p in profiles:
        if a.only and p["id"] != a.only:
            continue
        dest = build(cli, p)
        n = sum(1 for f in dest.rglob("*") if f.is_file())
        print(f"{p['id']}: {n} files")


if __name__ == "__main__":
    main()
