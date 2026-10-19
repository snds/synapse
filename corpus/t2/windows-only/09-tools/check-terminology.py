#!/usr/bin/env python3
"""Enforce YOUR terminology rules across the vault (optional, opt-in).

Define rules in `02-shared-references/terminology.md`, one per line, like:
    - avoid "foo" -> prefer "bar"    (reason)
This greps the markdown notes for each avoided term and reports every hit. No terms are
baked in — it is a no-op until you write some. Zero dependency; skips generated/dot output."""
import re
import sys
from pathlib import Path

WS = Path(__file__).resolve().parents[1]


def _dir(logical):
    _NUM = {"context": "06-context", "skills": "03-skills", "frameworks": "01-frameworks",
            "knowledge": "08-knowledge", "projects": "07-projects",
            "shared": "02-shared-references"}
    num = _NUM.get(logical, logical)
    if (WS / num).is_dir():
        return num
    if (WS / logical).is_dir():
        return logical
    return num


def _rules():
    f = WS / _dir("shared") / "terminology.md"
    rules = []
    try:
        text = f.read_text(encoding="utf-8")
    except OSError:
        return rules
    for line in text.splitlines():
        m = re.search(r'avoid\s+"([^"]+)"(?:.*?(?:->|prefer)\s*"([^"]+)")?', line, re.IGNORECASE)
        if m:
            rules.append((m.group(1), m.group(2) or ""))
    return rules


def main():
    rules = _rules()
    if not rules:
        print("check-terminology: no rules in " + _dir("shared")
              + "/terminology.md — nothing to check.")
        return 0
    scan = ("context", "skills", "frameworks", "knowledge", "projects", "shared")
    hits = 0
    for key in scan:
        base = WS / _dir(key)
        if not base.is_dir():
            continue
        for p in sorted(base.rglob("*.md")):
            if any(part.startswith(".") for part in p.relative_to(WS).parts):
                continue
            try:
                lines = p.read_text(encoding="utf-8").splitlines()
            except OSError:
                continue
            for i, line in enumerate(lines, 1):
                for term, prefer in rules:
                    if re.search(r"\b" + re.escape(term) + r"\b", line, re.IGNORECASE):
                        sug = ' -> prefer "' + prefer + '"' if prefer else ""
                        print("  " + str(p.relative_to(WS)) + ":" + str(i)
                              + ': "' + term + '"' + sug)
                        hits += 1
    print("\ncheck-terminology: " + str(hits) + " violation(s) across "
          + str(len(rules)) + " rule(s).")
    return 1 if hits else 0


if __name__ == "__main__":
    sys.exit(main())
