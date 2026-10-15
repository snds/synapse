#!/usr/bin/env python3
"""Name ledger: the app's name as the first fact (Stage 0 item 10; decisions D37, D43).

The name's one home is brand/brand.json (fact <id>.name). This script finds every other place
the name, or a former name, appears, classifies each appearance, and compares the result with
brand/name-ledger.json.

Classes:
  slot     inside <!-- sy:fact <id>.name -->…<!-- /sy:fact -->. Updated automatically.
  mention  the name in prose or user-facing text. A rename proposes an edit for review.
  route    a routing word (triggers, aliases). A rename adds the new word and keeps the old.
  path     lowercase forms in paths, repo names and folder names. A rename is a manual step.
  pinned   history: decision-log rows, ## History sections, sessions, archives, sy:pinned regions.
           Never changed.
  identifier  the name in a code identifier, a JSON key or a non-text JSON field. Always an error:
           identifiers use the neutral sy prefix (D37).
Former names are counted as former_mention, former_path and former_pinned.

The check fails on: an appearance in a file the ledger doesn't list, any identifier, or a slot
whose text differs from the brand name. Files whose matches are all unrelated (another product
with the same name) are listed under "unrelated" by hand.

Usage:
  python3 scripts/name-ledger.py [--vault DIR]               check (exit 1 on errors)
  python3 scripts/name-ledger.py [--vault DIR] --write       rewrite the ledger's file list
  python3 scripts/name-ledger.py [--vault DIR] --rename NEW  print the impact review of a rename
  python3 scripts/name-ledger.py --apply-slots               set every brand slot to the current name
  python3 scripts/name-ledger.py --self-test                 prove the classifier catches what it must
"""
import argparse
import collections
import datetime
import fnmatch
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BRAND = ROOT / "brand" / "brand.json"
LEDGER = ROOT / "brand" / "name-ledger.json"
TEXT_KEYS = {"title", "label", "description", "notes", "note", "summary", "used_for", "why", "reason", "status", "watch", "what", "on_rename"}
ROUTE_KEYS = {"triggers", "aliases", "keywords"}
PATH_KEYS = {"repo", "path", "url", "folder", "root", "file", "out", "value"}
CODE = {".py", ".js", ".ts", ".tsx", ".rs", ".sh", ".toml"}
SKIP = {".png", ".jpg", ".jpeg", ".gif", ".pdf", ".ico", ".woff", ".woff2", ".zip"}


def term_rx(term):
    return re.compile(r"(?<![A-Za-z])" + re.escape(term) + r"(?![A-Za-z])", re.I)


def git_files(root):
    out = subprocess.run(["git", "-C", str(root), "ls-files", "-z"], capture_output=True, text=True, check=True).stdout
    return [p for p in out.split("\0") if p and Path(p).suffix.lower() not in SKIP]


def is_pinned_path(rel, patterns):
    return any(fnmatch.fnmatch(rel, pat) for pat in patterns)


def code_ranges(line):
    """Inline code spans in a Markdown line. Markers inside them are text, not markers."""
    return [(m.start(), m.end()) for m in re.finditer(r"(`+)(?!`).*?(?<!`)\1(?!`)", line)]


def classify_md(rel, text, terms, fact, pinned_file):
    """Line-level classes for Markdown."""
    hits = collections.Counter()
    slot_rx = re.compile(r"<!-- sy:fact " + re.escape(fact) + r"(?: [^>]*)? -->(.*?)<!-- /sy:fact -->")
    drift = []
    in_history = in_pin = False
    is_decisions = rel.endswith("decisions.md")
    in_fence = False
    for line in text.splitlines():
        if line.lstrip().startswith(("```", "~~~")):
            in_fence = not in_fence
        if line.startswith("## ") and not in_fence:
            in_history = line.strip().lower().startswith("## history")
        if "<!-- sy:pinned -->" in line:
            in_pin = True
        pinned = pinned_file or in_history or in_pin or (is_decisions and re.match(r"^\| D\d+ ", line))
        code = code_ranges(line)
        slots = [] if in_fence else [(m.start(1), m.end(1), m.group(1)) for m in slot_rx.finditer(line)
                                     if not any(a <= m.start() < b for a, b in code)]
        for s0, s1, val in slots:
            if val != terms["current"]:
                drift.append(val)
        route_line = re.search(r"\btriggers?\b\s*:", line, re.I) is not None
        for kind_prefix, words in (("", [terms["current"]]), ("former_", terms["former"])):
            for w in words:
                for m in term_rx(w).finditer(line):
                    if not kind_prefix and any(s0 <= m.start() < s1 for s0, s1, _ in slots):
                        hits["slot"] += 1
                    elif pinned:
                        hits[kind_prefix + "pinned"] += 1
                    elif route_line and not kind_prefix:
                        hits["route"] += 1
                    elif m.group(0) == w:
                        hits[kind_prefix + "mention"] += 1
                    else:
                        hits[kind_prefix + "path"] += 1
        if "<!-- /sy:pinned -->" in line:
            in_pin = False
    return hits, drift, []


def classify_json(rel, text, terms, brand_file):
    hits, idents = collections.Counter(), []
    try:
        data = json.loads(text)
    except ValueError:
        return classify_text(rel, text, terms)
    words = [("", terms["current"])] + [("former_", f) for f in terms["former"]]

    def walk(node, key, trail):
        if isinstance(node, dict):
            for k, v in node.items():
                for pre, w in words:
                    if term_rx(w).search(k):
                        idents.append(f"{trail}{k} (key)")
                walk(v, k, f"{trail}{k}.")
        elif isinstance(node, list):
            for v in node:
                walk(v, key, trail)
        elif isinstance(node, str):
            for pre, w in words:
                for m in term_rx(w).finditer(node):
                    if brand_file:
                        continue  # the home itself
                    if key in ROUTE_KEYS and not pre:
                        hits["route"] += 1
                    elif key in TEXT_KEYS:
                        hits[pre + ("mention" if m.group(0) == w else "path")] += 1
                    elif key in PATH_KEYS:
                        hits[pre + "path"] += 1
                    else:
                        idents.append(f"{trail.rstrip('.')} = {node[:60]!r}")
    walk(data, None, "")
    return hits, [], idents


C_LIKE = {".js", ".ts", ".tsx", ".rs"}
RUST_RAW = re.compile(r'r(#*)"')


def code_spans(text, suffix):
    """String and comment ranges for a whole file. Strings may span lines, so the scan never resets
    at a line break. Rust treats ' as a char or lifetime, not a string; raw strings are handled."""
    line_comment = "//" if suffix in C_LIKE else "#"
    if suffix == ".rs":
        quotes = ['"']
    elif suffix in C_LIKE:
        quotes = ['"', "'", "`"]
    else:
        quotes = ['"""', "'''", '"', "'"]
    spans, i, n = [], 0, len(text)
    while i < n:
        if text.startswith(line_comment, i):
            j = text.find("\n", i)
            j = n if j < 0 else j
        elif suffix in C_LIKE and text.startswith("/*", i):
            j = text.find("*/", i + 2)
            j = n if j < 0 else j + 2
        elif suffix == ".rs" and (m := RUST_RAW.match(text, i)) and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] == "_")):
            close = '"' + m.group(1)
            j = text.find(close, m.end())
            j = n if j < 0 else j + len(close)
        elif (q := next((q for q in quotes if text.startswith(q, i)), None)):
            j = i + len(q)
            while j < n:
                if text[j] == "\\":
                    j += 2
                    continue
                if text.startswith(q, j):
                    j += len(q)
                    break
                if len(q) == 1 and suffix == ".py" and text[j] == "\n":
                    break  # a one-quote Python string ends at the line
                j += 1
        else:
            i += 1
            continue
        spans.append((i, j))
        i = j
    return spans


def classify_code(rel, text, terms):
    """Comments, docstrings and strings may hold the name; bare code may not."""
    hits, idents = collections.Counter(), []
    spans = code_spans(text, Path(rel).suffix)
    words = [("", terms["current"])] + [("former_", f) for f in terms["former"]]
    for pre, w in words:
        for m in term_rx(w).finditer(text):
            if any(a <= m.start() < b for a, b in spans):
                hits[pre + ("mention" if m.group(0) == w else "path")] += 1
            else:
                n = text.count("\n", 0, m.start()) + 1
                line = text.splitlines()[n - 1] if text.splitlines() else ""
                idents.append(f"line {n}: {line.strip()[:70]}")
    return hits, [], idents


def classify_text(rel, text, terms):
    hits = collections.Counter()
    for line in text.splitlines():
        comment = line.lstrip().startswith("#")
        for pre, w in [("", terms["current"])] + [("former_", f) for f in terms["former"]]:
            for m in term_rx(w).finditer(line):
                hits[pre + ("mention" if comment and m.group(0) == w else "path")] += 1
    return hits, [], []


def scan(root_name, root, terms, fact, pinned_paths):
    rx = re.compile("|".join(term_rx(t).pattern for t in [terms["current"]] + terms["former"]), re.I)
    results = {}
    for rel in git_files(root):
        if root_name == "repo" and rel == "brand/name-ledger.json":
            continue  # the record itself
        p = root / rel
        try:
            text = p.read_text(encoding="utf-8")
        except (UnicodeDecodeError, OSError):
            continue
        if not rx.search(text):
            continue
        pinned_file = is_pinned_path(rel, pinned_paths)
        suffix = p.suffix.lower()
        if suffix == ".md":
            hits, drift, idents = classify_md(rel, text, terms, fact, pinned_file)
        elif suffix == ".json":
            hits, drift, idents = classify_json(rel, text, terms, root_name == "repo" and rel == "brand/brand.json")
        elif suffix in CODE:
            hits, drift, idents = classify_code(rel, text, terms)
        else:
            hits, drift, idents = classify_text(rel, text, terms)
        if pinned_file:
            hits = collections.Counter({("former_pinned" if k.startswith("former_") else "pinned"): v for k, v in hits.items()})
            idents = []
        results[(root_name, rel)] = {"kinds": dict(sorted(hits.items())), "drift": drift, "identifiers": idents}
    return results


def load():
    brand = json.loads(BRAND.read_text())
    ledger = json.loads(LEDGER.read_text()) if LEDGER.exists() else {"files": [], "unrelated": [], "external": [], "pinned_paths": []}
    terms = {"current": brand["name"], "former": [f["name"] for f in brand.get("former_names", [])]}
    return brand, ledger, terms, f"{brand['id']}.name"


def run_scan(args, ledger, terms, fact):
    res = scan("repo", ROOT, terms, fact, ledger.get("pinned_paths", []))
    if args.vault:
        res.update(scan("vault", Path(args.vault).expanduser(), terms, fact, ledger.get("pinned_paths", [])))
    return res


def check(args):
    brand, ledger, terms, fact = load()
    res = run_scan(args, ledger, terms, fact)
    roots = {"repo"} | ({"vault"} if args.vault else set())
    known = {(f["root"], f["path"]): f for f in ledger["files"]}
    unrelated = {(u["root"], u["path"]) for u in ledger.get("unrelated", [])}
    errors, warnings, info = [], [], []
    for key, r in sorted(res.items()):
        if key in unrelated:
            continue
        if key not in known and not is_pinned_path(key[1], ledger.get("pinned_paths", [])):
            errors.append(f"untracked: {key[0]}:{key[1]} {r['kinds']}")
        for i in r["identifiers"]:
            errors.append(f"identifier: {key[0]}:{key[1]}: {i}")
        for d in r["drift"]:
            errors.append(f"slot drift: {key[0]}:{key[1]} has {d!r}, brand says {terms['current']!r} (run --apply-slots)")
        if key in known and known[key]["kinds"] != r["kinds"]:
            info.append(f"counts changed: {key[0]}:{key[1]} {known[key]['kinds']} -> {r['kinds']}")
    for key in known:
        if key[0] in roots and key not in res:
            warnings.append(f"stale entry (no appearances now): {key[0]}:{key[1]}")
    total = collections.Counter()
    for key, r in res.items():
        if key not in unrelated:
            total.update(r["kinds"])
    print(f"fact {fact} = {terms['current']!r}; former {terms['former']}; scanned {', '.join(sorted(roots))}")
    print(f"{len(res)} files with appearances; totals {dict(sorted(total.items()))}")
    for label, items in (("ERROR", errors), ("WARN", warnings), ("INFO", info)):
        for line in items:
            print(f"{label} {line}")
    if info:
        print("Counts changed: run --write to refresh the ledger after review.")
    print("name ledger: OK" if not errors else f"name ledger: {len(errors)} error(s)")
    return 1 if errors else 0


def write(args):
    brand, ledger, terms, fact = load()
    res = run_scan(args, ledger, terms, fact)
    unrelated = {(u["root"], u["path"]) for u in ledger.get("unrelated", [])}
    keep = [f for f in ledger["files"] if not args.vault and f["root"] == "vault"]
    files = keep + [{"root": k[0], "path": k[1], "kinds": r["kinds"]} for k, r in sorted(res.items())
                    if k not in unrelated and not is_pinned_path(k[1], ledger.get("pinned_paths", []))]
    files.sort(key=lambda f: (f["root"], f["path"]))
    out = {"fact": fact, "updated": datetime.date.today().isoformat(), "pinned_paths": ledger.get("pinned_paths", []),
           "files": files, "unrelated": ledger.get("unrelated", []), "external": ledger.get("external", [])}
    LEDGER.write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n")
    print(f"wrote {LEDGER.relative_to(ROOT)}: {len(files)} files")
    return 0


def rename(args):
    brand, ledger, terms, fact = load()
    res = run_scan(args, ledger, terms, fact)
    unrelated = {(u["root"], u["path"]) for u in ledger.get("unrelated", [])}
    by = collections.defaultdict(list)
    for key, r in sorted(res.items()):
        if key in unrelated:
            continue
        for k, v in r["kinds"].items():
            by[k].append((f"{key[0]}:{key[1]}", v))
    old, new = terms["current"], args.rename
    plan = [
        ("slot", "Updated automatically"),
        ("mention", f"Proposed edit, reviewed file by file ({old} -> {new})"),
        ("route", f"Add '{new.lower()}' as a routing word; keep '{old.lower()}' as an alias"),
        ("path", "Manual step: rename the folder or repo first, then re-point these"),
        ("pinned", "Unchanged: history"),
        ("former_mention", "Unchanged unless reviewed (they name an older name)"),
        ("former_path", "Unchanged unless reviewed"),
        ("former_pinned", "Unchanged: history"),
    ]
    print(f"# Impact review: rename {old!r} to {new!r}\n")
    print(f"1. brand/brand.json: name -> {new!r}; add {old!r} to former_names with today's date and the decision id.")
    print("2. Identifiers: none to change (D37 keeps them neutral).\n")
    print("| Class | Appearances | Files | What happens |\n|---|---|---|---|")
    for k, what in plan:
        rows = by.get(k, [])
        print(f"| {k} | {sum(v for _, v in rows)} | {len(rows)} | {what} |")
    for k in ("mention", "route", "path"):
        if by.get(k):
            print(f"\n## {k}\n")
            for f, v in sorted(by[k], key=lambda x: -x[1]):
                print(f"- {f} ({v})")
    if ledger.get("external"):
        print("\n## Outside the scanned files\n")
        for e in ledger["external"]:
            print(f"- **{e['what']}** `{e['value']}`: {e['on_rename']}")
    return 0


def apply_slots(args):
    brand, ledger, terms, fact = load()
    rx = re.compile(r"(<!-- sy:fact " + re.escape(fact) + r"(?: [^>]*)? -->)(.*?)(<!-- /sy:fact -->)")
    changed = 0
    for rel in git_files(ROOT):
        p = ROOT / rel
        if p.suffix != ".md":
            continue
        text = p.read_text(encoding="utf-8")
        out, in_fence = [], False
        for line in text.split("\n"):
            if line.lstrip().startswith(("```", "~~~")):
                in_fence = not in_fence
            if not in_fence:
                code = code_ranges(line)
                line = rx.sub(lambda m: m.group(0) if any(a <= m.start() < b for a, b in code)
                              else m.group(1) + terms["current"] + m.group(3), line)
            out.append(line)
        new = "\n".join(out)
        if new != text:
            p.write_text(new, encoding="utf-8")
            changed += 1
    print(f"slots updated in {changed} file(s)")
    return 0


def self_test(args):
    terms, fact = {"current": "Synapse", "former": ["Switchyard"]}, "n-v1jhd2e8.name"
    cases = []
    h, d, i = classify_json("x.json", '{"synapse_uses": "a", "title": "Synapse", "repo": "~/Projects/synapse", "mode": "synapse"}', terms, False)
    cases += [("JSON key carrying the name is an identifier", any("(key)" in x for x in i)),
              ("JSON non-text field carrying the name is an identifier", any("mode" in x for x in i)),
              ("JSON title is a mention, repo is a path", h["mention"] == 1 and h["path"] == 1)]
    h, d, i = classify_code("x.py", 'synapse_mode = 1\nOUT = "~/Projects/synapse"  # Synapse output\n', terms)
    cases += [("Code identifier is caught", len(i) == 1), ("Strings and comments are allowed", h["path"] == 1 and h["mention"] == 1)]
    rs = 'let note = format!(\n    "first line\\n\\\n     sealed by Synapse, open it in Synapse\\n"\n);\nlet synapse_mode = 1; // Synapse comment\nfn f<\'a>(x: &\'a str) {}\n'
    h3, _, i3 = classify_code("x.rs", rs, terms)
    cases += [("A string spanning lines is text, not code (Rust)", h3["mention"] == 3 and len(i3) == 1 and "synapse_mode" in i3[0])]
    md = "# <!-- sy:fact n-v1jhd2e8.name -->Synapsis<!-- /sy:fact -->\n| D37 | Synapse |\n## History\n- Synapse began\n## Next\nSynapse at `~/Projects/synapse`, was Switchyard.\n"
    h, d, i = classify_md("docs/plan/decisions.md", md, terms, fact, False)
    h2, d2, _ = classify_md("x.md", "Example: `<!-- sy:fact n-v1jhd2e8.name -->Old<!-- /sy:fact -->`\n", terms, fact, False)
    cases += [("A slot shown inside code is text, not a slot", d2 == [] and h2["slot"] == 0)]
    cases += [("Slot drift is caught", d == ["Synapsis"]),
              ("Decision rows and History are pinned", h["pinned"] == 2),
              ("Prose, path and former name are told apart", h["mention"] == 1 and h["path"] == 1 and h["former_mention"] == 1)]
    for name, ok in cases:
        print(("ok   " if ok else "FAIL ") + name)
    return 0 if all(ok for _, ok in cases) else 1


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--vault")
    ap.add_argument("--write", action="store_true")
    ap.add_argument("--rename")
    ap.add_argument("--apply-slots", action="store_true")
    ap.add_argument("--self-test", action="store_true")
    a = ap.parse_args()
    sys.exit(self_test(a) if a.self_test else write(a) if a.write else rename(a) if a.rename
             else apply_slots(a) if a.apply_slots else check(a))
