#!/usr/bin/env python3
"""Create's templates hold nobody's private content (Stage 3 item 9, threat U9, D105).

Every file in templates/create/ and templates/defaults/ is checked for what personal or employer content looks like
without naming it: email addresses, web addresses other than example domains, home-folder paths,
phone numbers and the app's codename (its one home is brand/brand.json). The real deny list is
private and stays on Sean's Mac; this is the shape check CI can run. `--self-test` plants one of
each and requires every one caught.

Usage: python3 scripts/template-check.py [--self-test]
"""
import json
import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
TEMPLATES = REPO / "templates" / "create"
# The starter defaults (Stage L item L6.5) go into new workspaces too.
DEFAULTS = REPO / "templates" / "defaults"
NAME = json.loads((REPO / "brand" / "brand.json").read_text())["name"]

PATTERNS = [
    ("an email address", re.compile(r"[\w.+-]+@[\w-]+\.[\w.]+")),
    ("a web address outside the example domains", re.compile(r"https?://(?!(?:www\.)?example\.(?:com|org|net|invalid)\b|agents\.md\b)[^\s)>\]]+")),
    ("a home-folder path", re.compile(r"(?:/Users/|/home/|C:\\\\Users\\\\)(?!you\b)[A-Za-z][\w.-]*")),
    # A phone's shape (an international or a parenthesized area code), never a date.
    ("a phone number", re.compile(r"\+\d{1,3} ?\(?\d{2,4}\)?[ .-]?\d{3}[ .-]?\d{3,4}|\(\d{3}\) ?\d{3}-\d{4}")),
    ("the app's codename", re.compile(rf"\b{re.escape(NAME)}\b", re.IGNORECASE)),
]


def findings(text):
    return [(what, m.group(0)) for what, rx in PATTERNS for m in rx.finditer(text)]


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
    files = sorted(p for d in (TEMPLATES, DEFAULTS) for p in d.rglob("*") if p.is_file())
    for p in files:
        for what, hit in findings(p.read_text()):
            bad.append(f"{p.relative_to(REPO)}: {what}: {hit}")
    for b in bad:
        print(f"  {b}")
    print(f"template check: {'FAIL' if bad else 'OK'} — {len(files)} files")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
