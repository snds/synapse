#!/usr/bin/env python3
"""Check a workspace against the outside standards its files rely on (Stage 0, item 4).

Deterministic and read-only. It reads Markdown, JSON and text files and reports:
  - frontmatter values that YAML 1.1 and YAML 1.2 readers read differently
    (yes/no/on/off, base-60 numbers like 1:30, leading-zero numbers like 0755)
  - frontmatter that is invalid or fragile in any reader: tabs, duplicate top-level keys,
    unquoted [[wikilinks]] (YAML reads them as nested lists)
  - flow-style lists ([a, b]), which strict readers such as skills-ref reject
  - bare dates, which some readers turn into date objects and others keep as text
  - unquoted version-like values (1.10 loads as the number 1.1) and date-times without an
    offset (Obsidian's "Date & time" form, which RFC 3339 and JSON Schema reject)
  - body syntax only Obsidian renders: embeds, highlights, %% comments, block ids,
    and callout types outside GitHub's five alerts
  - llms.txt shape (llmstxt.org): H1 first, optional blockquote, H2 sections of link lists
  - AGENTS.md sizes against Codex's 32 KiB instruction window
  - which JSON Schema dialects the workspace's schemas declare
  - MCP protocol revisions named in the workspace's own tools

Counts go to stdout. With --out, per-file detail (paths can name private projects) is written
there, never to the repo.

Usage: python3 scripts/standards-lint.py <workspace-root> [--out FILE]
"""
import collections
import json
import re
import sys
from pathlib import Path

SKIP_DIRS = {".git", "node_modules", ".obsidian", "_archive", ".venv", "__pycache__"}
B11 = re.compile(r"^(y|Y|yes|Yes|YES|n|N|no|No|NO|on|On|ON|off|Off|OFF)$")
SEXA = re.compile(r"^[-+]?\d+(:[0-5]?\d)+$")
OCT = re.compile(r"^0\d+$")
DATE = re.compile(r"^\d{4}-\d{2}-\d{2}$")
DATETIME_NO_OFFSET = re.compile(r"^\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}(:\d{2}(\.\d+)?)?$")
VERSIONISH = re.compile(r"^\d+\.\d+(\.\d+)?$")
KV = re.compile(r"^([A-Za-z_][\w.-]*):(?:\s+(.*))?$")
ITEM = re.compile(r"^\s*-\s+(.*)$")
GH_ALERTS = {"note", "tip", "important", "warning", "caution"}
BODY = {
    "embed": re.compile(r"!\[\[[^\]]+\]\]"),
    "highlight": re.compile(r"(?<![=\w])==[^=\s][^=]*==(?!=)"),
    "percent-comment": re.compile(r"%%"),
    "block-id": re.compile(r"\s\^[A-Za-z0-9-]+\s*$"),
    "wikilink": re.compile(r"(?<!!)\[\[[^\]]+\]\]"),
    "html-comment": re.compile(r"<!--"),
}
CALLOUT = re.compile(r"^\s*>\s*\[!([A-Za-z-]+)\]")
MCP_REV = re.compile(r"protocol[_ ]?version[\"']?\s*[:=]\s*[\"'](\d{4}-\d{2}-\d{2})[\"']", re.I)


def walk(root, suffixes):
    for p in root.rglob("*"):
        if p.suffix in suffixes and p.is_file() and not (set(p.relative_to(root).parts[:-1]) & SKIP_DIRS):
            yield p


def split_frontmatter(text):
    if not text.startswith("---\n"):
        return None, text
    end = text.find("\n---", 4)
    if end < 0:
        return None, text
    return text[4:end], text[end + 4:]


def scalar(v):
    v = v.split(" #", 1)[0].strip()
    if not v or v[0] in "\"'|>&*!":
        return None  # quoted, block or tagged: read the same everywhere
    return v


def check_frontmatter(fm):
    hits, keys = collections.Counter(), collections.Counter()
    for line in fm.splitlines():
        if "\t" in line[: len(line) - len(line.lstrip())]:
            hits["tab-indent"] += 1
        m = KV.match(line)
        key = None
        if m:
            key = m.group(1)
            keys[key] += 1
            v = m.group(2)
        else:
            mi = ITEM.match(line)
            v = mi.group(1) if mi else None
        if v is None:
            continue
        if v.lstrip().startswith("[[") or re.match(r"^\[\s*\[\[", v.strip()):
            hits["unquoted-wikilink"] += 1
            continue
        s = scalar(v)
        if s is None:
            continue
        if s.startswith("["):
            hits["flow-list"] += 1
        elif B11.match(s):
            hits["yaml11-bool"] += 1
        elif SEXA.match(s):
            hits["yaml11-base60"] += 1
        elif OCT.match(s):
            hits["yaml11-octal"] += 1
        elif DATE.match(s):
            hits["bare-date"] += 1
        elif DATETIME_NO_OFFSET.match(s):
            hits["datetime-no-offset"] += 1
        elif VERSIONISH.match(s) and key and "version" in key.lower():
            hits["unquoted-version"] += 1
    dup = [k for k, c in keys.items() if c > 1]
    if dup:
        hits["duplicate-key"] += len(dup)
    return hits


def check_body(body):
    hits = collections.Counter()
    fence = False
    for line in body.splitlines():
        if line.lstrip().startswith(("```", "~~~")):
            fence = not fence
            continue
        if fence:
            continue
        for name, rx in BODY.items():
            if rx.search(line):
                hits[name] += 1
        c = CALLOUT.match(line)
        if c:
            hits["callout-github" if c.group(1).lower() in GH_ALERTS else "callout-obsidian-only"] += 1
    return hits


def check_llms(path):
    lines = [l for l in path.read_text(encoding="utf-8", errors="replace").splitlines()]
    nonblank = [l for l in lines if l.strip()]
    problems = []
    if not nonblank or not nonblank[0].startswith("# "):
        problems.append("first line is not an H1")
    if sum(1 for l in lines if l.startswith("# ")) != 1:
        problems.append("needs exactly one H1")
    h2 = [i for i, l in enumerate(lines) if l.startswith("## ")]
    if not h2:
        problems.append("no H2 sections")
    bad_items = 0
    for i in h2:
        for l in lines[i + 1:]:
            if l.startswith("## "):
                break
            if l.strip().startswith("- ") and not re.match(r"^\s*-\s+\[[^\]]+\]\([^)]+\)(:\s.*)?$", l):
                bad_items += 1
    if bad_items:
        problems.append(f"{bad_items} list items in sections are not '- [name](url): notes' links")
    return {"h2_sections": len(h2), "has_blockquote": any(l.startswith("> ") for l in lines), "problems": problems,
            "optional_section": any(l.strip().lower() == "## optional" for l in lines)}


def main(root, out):
    root = Path(root)
    fm_files, fm_hits, body_hits, body_files = 0, collections.Counter(), collections.Counter(), collections.Counter()
    detail = collections.defaultdict(list)
    for p in walk(root, {".md"}):
        text = p.read_text(encoding="utf-8", errors="replace")
        fm, body = split_frontmatter(text)
        rel = str(p.relative_to(root))
        if fm is not None:
            fm_files += 1
            h = check_frontmatter(fm)
            fm_hits.update(h)
            for k in h:
                detail[k].append(rel)
        b = check_body(body)
        body_hits.update(b)
        for k in b:
            body_files[k] += 1
            detail["body:" + k].append(rel)
    agents = []
    for p in walk(root, {".md"}):
        if p.name == "AGENTS.md":
            size = p.stat().st_size
            agents.append({"path": str(p.relative_to(root)), "bytes": size, "over_32k": size > 32768})
    schemas = collections.Counter()
    for p in walk(root, {".json"}):
        try:
            d = json.loads(p.read_text(encoding="utf-8"))
        except (ValueError, UnicodeDecodeError):
            continue
        if isinstance(d, dict) and isinstance(d.get("$schema"), str) and "json-schema.org" in d["$schema"]:
            schemas[d["$schema"]] += 1
    mcp = collections.Counter()
    for p in walk(root, {".py", ".ts", ".js", ".json", ".toml", ".rs"}):
        try:
            for m in MCP_REV.finditer(p.read_text(encoding="utf-8", errors="replace")):
                mcp[m.group(1)] += 1
                detail["mcp:" + m.group(1)].append(str(p.relative_to(root)))
        except OSError:
            pass
    llms = check_llms(root / "llms.txt") if (root / "llms.txt").exists() else None
    root_agents = next((a for a in agents if a["path"] == "AGENTS.md"), None)
    summary = {
        "markdown_with_frontmatter": fm_files,
        "frontmatter": dict(fm_hits.most_common()),
        "body_lines": dict(body_hits.most_common()),
        "body_files": dict(body_files.most_common()),
        "agents_md": {"count": len(agents), "root_bytes": root_agents and root_agents["bytes"],
                      "over_32k": sum(a["over_32k"] for a in agents), "largest_bytes": max((a["bytes"] for a in agents), default=0)},
        "json_schema_dialects": dict(schemas),
        "mcp_protocol_revisions": dict(mcp),
        "llms_txt": llms,
    }
    print(json.dumps(summary, indent=1))
    if out:
        Path(out).expanduser().write_text(json.dumps({"summary": summary, "agents_md": agents,
                                                     "files": {k: sorted(set(v)) for k, v in detail.items()}}, indent=1) + "\n")
    return 0


if __name__ == "__main__":
    args = sys.argv[1:]
    out = args[args.index("--out") + 1] if "--out" in args else None
    pos = [a for i, a in enumerate(args) if a != "--out" and (i == 0 or args[i - 1] != "--out")]
    if len(pos) != 1:
        sys.exit(__doc__)
    sys.exit(main(pos[0], out))
