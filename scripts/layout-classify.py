#!/usr/bin/env python3
"""Classify paths with a layout map exactly as scan-prepass.py and model-fit.py do (Python 3.13+
PurePosixPath.full_match, first matching rule wins, exclusions first). The Rust classifier in
sy-model is tested against this output.

Usage:
  python3 scripts/layout-classify.py <layout.json> --samples          sample paths from every rule (JSONL)
  python3 scripts/layout-classify.py <layout.json> --paths <file|->   one path per line (JSONL)
  python3 scripts/layout-classify.py <layout.json> --tree <dir>       every file under a folder (JSONL)
"""
import json
import re
import sys
from pathlib import Path, PurePosixPath


def classify(rel, rules, excl):
    p = PurePosixPath(rel)
    for x in excl:
        if p.full_match(x["match"]):
            return {"path": rel, "class": "excluded", "reason": x["reason"]}
    for r in rules:
        if p.full_match(r["match"]):
            return {"path": rel, "class": "typed", "type": r["type"], **({"subtype": r["subtype"]} if r.get("subtype") else {})}
    return {"path": rel, "class": "unknown"}


def samples(pattern):
    """A few concrete paths a pattern should (or nearly) match, including the edge cases of **."""
    def fill(pat, deep):
        pat = re.sub(r"\[!?([^\]])[^\]]*\]", r"\1", pat)
        pat = pat.replace("?", "q")
        segs = []
        for seg in pat.split("/"):
            if seg == "**":
                segs.extend(["d1", "d2"] if deep else [])
            else:
                segs.append(seg.replace("*", "s"))
        return "/".join(s for s in segs if s)
    out = {fill(pattern, False), fill(pattern, True), fill(pattern, True).upper()}
    return sorted(p for p in out if p)


def main():
    layout = json.loads(Path(sys.argv[1]).read_text())
    rules, excl = layout["layout"], layout.get("exclude", [])
    mode = sys.argv[2]
    if mode == "--samples":
        paths = sorted({p for r in rules + excl for p in samples(r["match"])} | {"README.md", "notes/loose.txt", "Zzz/unknown.bin"})
    elif mode == "--paths":
        src = sys.stdin if sys.argv[3] == "-" else open(sys.argv[3])
        paths = [ln.strip() for ln in src if ln.strip()]
    elif mode == "--tree":
        root = Path(sys.argv[3])
        paths = sorted(str(p.relative_to(root)) for p in root.rglob("*") if p.is_file())
    else:
        sys.exit(__doc__)
    for rel in paths:
        print(json.dumps(classify(rel, rules, excl), ensure_ascii=False))


if __name__ == "__main__":
    main()
