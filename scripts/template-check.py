#!/usr/bin/env python3
"""Create's templates hold nobody's private content (Stage 3 item 9, threat U9, D105).

Every file in templates/create/, templates/defaults/ and templates/rules/ is checked for what personal or employer content looks like
without naming it: email addresses, web addresses other than example domains, home-folder paths,
phone numbers and the app's codename (its one home is brand/brand.json). The real deny list is
private and stays on Sean's Mac; this is the shape check CI can run. `--self-test` plants one of
each and requires every one caught.

The filing rules (templates/rules/filing/) are copied from the workspace project, which owns them.
Each copy must match the hash in pin.json, and the rules' own shared examples must pass.

Usage: python3 scripts/template-check.py [--self-test]
"""
import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
TEMPLATES = REPO / "templates" / "create"
# The starter defaults (Stage L item L6.5) go into new workspaces too.
DEFAULTS = REPO / "templates" / "defaults"
# Rules shared with the workspace project go into every workspace.
RULES = REPO / "templates" / "rules"
NAME = json.loads((REPO / "brand" / "brand.json").read_text())["name"]

PATTERNS = [
    ("an email address", re.compile(r"[\w.+-]+@[\w-]+\.[\w.]+")),
    ("a web address outside the example domains", re.compile(r"https?://(?!(?:www\.)?example\.(?:com|org|net|invalid)\b|agents\.md\b|github\.com/acme/)[^\s)>\]]+")),
    ("a home-folder path", re.compile(r"(?:/Users/|/home/|C:\\\\Users\\\\)(?!you\b)[A-Za-z][\w.-]*")),
    # A phone's shape (an international or a parenthesized area code), never a date.
    ("a phone number", re.compile(r"\+\d{1,3} ?\(?\d{2,4}\)?[ .-]?\d{3}[ .-]?\d{3,4}|\(\d{3}\) ?\d{3}-\d{4}")),
    ("the app's codename", re.compile(rf"\b{re.escape(NAME)}\b", re.IGNORECASE)),
]


def findings(text):
    return [(what, m.group(0)) for what, rx in PATTERNS for m in rx.finditer(text)]


def filing_problems(folder):
    """The copied filing rules: each file against its pin, then their own checks."""
    pin = json.loads((folder / "pin.json").read_text())
    bad = [f"{n}: differs from the copy pinned at {pin['commit'][:7]}" for n, want in pin["files"].items()
           if hashlib.sha256((folder / n).read_bytes()).hexdigest() != want]
    if json.loads((folder / "filing-rules.json").read_text())["version"] != pin["version"]:
        bad.append("filing-rules.json: its version isn't the pinned one")
    for args in (["cases"], ["render", "--check"], ["--self-test"]):
        p = subprocess.run([sys.executable, str(folder / "filing-check.py"), *args], capture_output=True, text=True)
        if p.returncode:
            bad.append(f"filing-check.py {' '.join(args)}: {(p.stdout + p.stderr).strip()}")
    return bad


def main():
    if "--self-test" in sys.argv:
        planted = f"Mail jane.doe@acme.example.co, see https://intranet.acme.co/x, /Users/jdoe/notes, call +1 (415) 555-0100, {NAME}."
        got = {w for w, _ in findings(planted)}
        missing = [w for w, _ in PATTERNS if w not in got]
        clean = findings("See https://example.com and https://agents.md, a path /Users/you/Projects, the date 2026-10-18.")
        if missing or clean:
            print(f"template check self-test: FAIL — missed {missing}, false alarms {clean}")
            return 1
        print(f"template check self-test: PASS — {len(PATTERNS)} kinds caught, none on clean text")
        return 0
    bad = []
    files = sorted(p for d in (TEMPLATES, DEFAULTS, RULES) for p in d.rglob("*")
                   if p.is_file() and p.name != "pin.json" and "__pycache__" not in p.parts)
    for p in files:
        for what, hit in findings(p.read_text()):
            bad.append(f"{p.relative_to(REPO)}: {what}: {hit}")
    bad += filing_problems(RULES / "filing")
    for b in bad:
        print(f"  {b}")
    print(f"template check: {'FAIL' if bad else 'OK'} — {len(files)} files")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
