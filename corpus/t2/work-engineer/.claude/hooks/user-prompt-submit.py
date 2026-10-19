#!/usr/bin/env python3
"""UserPromptSubmit hook — surface skills/knowledge whose OWN triggers match the prompt.

DATA-DRIVEN, NOT HARDCODED: it reads this workspace's `skills.registry.json` (generated
from every skill's front matter) and the knowledge index. A skill routes on the triggers
it declares — there is no built-in routing table, so this works for anyone's workspace.

Read-only, local, no network. On ANY error it stays silent and prints nothing, so it can
never block or corrupt a prompt. Output (matched pointers) is added to the model's context.
"""
import json
import re
import sys
from pathlib import Path

WS = Path(__file__).resolve().parents[2]


def _dir(logical):
    _NUM = {"skills": "03-skills", "knowledge": "08-knowledge"}
    num = _NUM.get(logical, logical)
    if (WS / num).is_dir():
        return num
    if (WS / logical).is_dir():
        return logical
    return num


def _registry():
    f = WS / _dir("skills") / "skills.registry.json"
    try:
        return json.loads(f.read_text(encoding="utf-8")).get("skills", [])
    except Exception:
        return []


def _knowledge_triggers():
    """Index lines like `- [entry](path) — … · Triggers: a, b` declare their own triggers."""
    f = WS / _dir("knowledge") / "_INDEX.md"
    out = []
    try:
        text = f.read_text(encoding="utf-8")
    except OSError:
        return out
    for line in text.splitlines():
        m = re.search(r"[Tt]riggers?:\s*(.+)$", line)
        if not m:
            continue
        trg = [t.strip().lower() for t in re.split(r"[,;]", m.group(1)) if t.strip()]
        lm = re.search(r"\[([^\]]+)\]\(([^)]+)\)", line)
        if trg:
            out.append((lm.group(1) if lm else line.strip(),
                        lm.group(2) if lm else "", trg))
    return out


def _match(prompt, triggers):
    p = prompt.lower()
    return [t for t in triggers if t and t in p]


def main():
    try:
        data = json.load(sys.stdin)
    except Exception:
        return 0
    prompt = str(data.get("prompt") or data.get("user_prompt") or "")
    if not prompt.strip():
        return 0
    hits = []
    for s in _registry():
        m = _match(prompt, [t.lower() for t in s.get("triggers", [])])
        if m:
            hits.append(("skill", s.get("name", ""), s.get("path", ""), m))
    for label, path, trg in _knowledge_triggers():
        m = _match(prompt, trg)
        if m:
            hits.append(("knowledge", label, path, m))
    if not hits:
        return 0
    lines = ["# Workspace router — relevant to this prompt", ""]
    for kind, name, path, m in hits:
        where = f" -> `{path}`" if path else ""
        lines.append(f"- **{kind}: {name}**{where} (matched: {', '.join(sorted(set(m)))})")
    lines += ["", "_Load the matched skill(s) before answering; read matched knowledge first._"]
    sys.stdout.write("\n".join(lines))
    return 0


if __name__ == "__main__":
    sys.exit(main())
