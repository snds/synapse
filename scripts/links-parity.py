#!/usr/bin/env python3
"""Synapse and the workspace's own link report agree: run both on one workspace and compare every
broken link, ambiguous link and missing heading or block mark, with its line.

The workspace's report is `09-tools/vault_links.py report --json`; Synapse's is `sy check --json`
(`links.resolve`, `links.ambiguous`, `links.anchor`). Both read the workspace; neither writes to it.
Synapse gives one issue per target and file, at its first line, so the report is reduced to the
same. Files Synapse's scan leaves out (imported packs and an editor plugin's folder) are left out
of both.

Usage: python3 scripts/links-parity.py <workspace> <sy-binary> <layout.json>
Prints counts and differences. Exits 1 when they differ.
"""
import json
import re
import subprocess
import sys
import tempfile

LEFT_OUT = ("copilot/", "07-projects/18-bootstrap-generator/")


def output(cmd):
    out = subprocess.run(cmd, capture_output=True, text=True)
    if not out.stdout.strip():
        sys.exit(f"{cmd[0]} printed nothing: {out.stderr.strip()[-400:]}")
    return json.loads(out.stdout)


def workspace_report(ws):
    rep = output([sys.executable, f"{ws}/09-tools/vault_links.py", "report", "--json"])
    found = {}
    for kind, check in [("broken", "links.resolve"), ("ambiguous", "links.ambiguous"),
                        ("missing_heading", "links.anchor"), ("missing_block", "links.anchor")]:
        for r in rep[kind]:
            path, line = r["at"].rsplit(":", 1)
            mark = r.get("heading") or ("^" + r["block"] if r.get("block") else None)
            key = (check, path, r["target"] + (f"#{mark}" if mark else ""))
            found[key] = min(int(line), found.get(key, sys.maxsize))
    return {(*k, line) for k, line in found.items() if not k[1].startswith(LEFT_OUT)}, rep["links"]


def sy_report(ws, sy, layout):
    with tempfile.TemporaryDirectory() as tmp:
        issues = output([sy, "check", ws, "--layout", layout, "--db", f"{tmp}/index.sqlite", "--json", "--all"])["issues"]
    found = set()
    for i in issues:
        # Only links in the text have a line; Related blocks and skill fields are other rules.
        if i["check"] in ("links.resolve", "links.ambiguous", "links.anchor") and i.get("line"):
            found.add((i["check"], i["nodes"][0], re.search(r"\[\[(.+?)\]\]", i["summary"]).group(1), i["line"]))
    return found


def main():
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    ws, sy, layout = sys.argv[1:]
    theirs, links = workspace_report(ws)
    ours = sy_report(ws, sy, layout)
    print(f"{links} links; the workspace reports {len(theirs)}, Synapse {len(ours)}, both {len(theirs & ours)}")
    for name, only in [("only the workspace", theirs - ours), ("only Synapse", ours - theirs)]:
        for check, path, target, line in sorted(only):
            print(f"  {name}: {check} {path}:{line} [[{target}]]")
    sys.exit(theirs != ours)


if __name__ == "__main__":
    main()
