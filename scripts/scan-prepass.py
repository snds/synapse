#!/usr/bin/env python3
"""Deterministic pre-pass for a deep scan (protocol: docs/stage-0/scan-protocol-v1.md).

Builds the link graph of a workspace, runs every check that needs no judgment, uses the
routing oracle to find what no request can reach, and splits the agentic work into packets
so that every node is assigned to exactly one pass.

Usage:
  python3 scripts/scan-prepass.py <workspace> <layout.json> <oracle.jsonl> <out-dir> [--scan ID] [--today YYYY-MM-DD]
Needs: pyyaml. Writes graph.json, findings-deterministic.jsonl, packets/*.json, summary.json.
Output can contain workspace content: write it outside any repo when the workspace is Sean's.
"""
import collections
import datetime
import json
import re
import sys
from pathlib import Path, PurePosixPath

import yaml

DESIGN_PACKETS = {
    "p1": ["design-foundations", "found-color", "found-composition", "found-hierarchy", "found-perception", "found-typography",
           "lead-ui-designer", "lead-graphic-designer", "lead-art-director", "lead-type-designer", "type", "lead-icon-artist",
           "lead-vector-designer", "material-symbols-project", "svg-font-extraction", "variable-icon-font-architect"],
    "p2": ["ds", "ds-advisor", "design-system-ops", "ds-generation-pipeline", "gen-manifest", "figma", "design-engineer"],
    "p3": ["lead-ux-designer", "lead-information-architect", "lead-information-designer", "lead-motion-designer", "motion",
           "lead-3d-designer", "lead-technical-digital-artist", "redesign", "omni-project"],
}
DOMAIN_PACKETS = {"engineering": "p4", "security": "p4", "data": "p4", "product": "p4", "career": "p4",
                  "game": "p5", "imaging": "p5", "science": "p5", "vision": "p5",
                  "quality": "p6", "accessibility": "p6", "workspace": "p6"}
PACKET_TITLES = {
    "p1": "Design: foundations, UI and visual craft", "p2": "Design: design systems and Figma",
    "p3": "Design: UX, information, motion and 3D", "p4": "Engineering, security, data, product, career",
    "p5": "Game, imaging, science, vision", "p6": "Quality, accessibility and workspace lenses",
    "p7": "Doctrine: frameworks, context, routes, contract, templates", "p8": "Knowledge: design and accessibility",
    "p9": "Projects, batons, tools and code",
    "p10": "Knowledge: engineering, cross-domain, research and other domains",
    "p11": "References and memory",
}
WIKI = re.compile(r"\[\[([^\]|#]+)(?:#[^\]|]*)?(?:\|[^\]]*)?\]\]")
MDLINK = re.compile(r"\]\((?!https?:|mailto:|#)([^)\s]+?\.md)(?:#[^)]*)?\)")
ROUTE_PATH = re.compile(r"(?:0\d|_[a-z]+)[\w./-]*\.md|03-skills/[\w-]+/SKILL\.md|08-knowledge/[\w./-]+\.md")


def classify(rel, rules, excl):
    p = PurePosixPath(rel)
    if any(p.full_match(x) for x in excl):
        return None
    return next((r for r in rules if p.full_match(r["match"])), {"type": "unknown"})


def split_frontmatter(text):
    m = re.match(r"^---\n(.*?)\n---\n(.*)$", text, re.S)
    if not m:
        return None, text, None
    try:
        return yaml.safe_load(m.group(1)) or {}, m.group(2), None
    except yaml.YAMLError as e:
        return None, m.group(2), str(e).splitlines()[0]


def strip_code(body):
    return re.sub(r"```.*?```", "", re.sub(r"`[^`\n]*`", "", body, flags=re.S), flags=re.S)


def main(ws, layout_file, oracle_file, out_dir, scan_id="t1-4e2b6cf-v1", today="2026-10-14"):
    ws, out = Path(ws), Path(out_dir)
    (out / "packets").mkdir(parents=True, exist_ok=True)
    layout = json.loads(Path(layout_file).read_text())
    rules, excl = layout["layout"], [e["match"] for e in layout.get("exclude", [])]
    reg = json.loads((ws / "03-skills/skills.registry.json").read_text())
    skills = reg.get("skills", {})
    chains = reg.get("load_chains", {})
    today_d = datetime.date.fromisoformat(today)

    # ---- nodes
    nodes = {}
    for f in sorted(ws.rglob("*")):
        if not f.is_file():
            continue
        rel = f.relative_to(ws).as_posix()
        r = classify(rel, rules, excl)
        if r is None:
            continue
        n = {"path": rel, "type": r["type"], "subtype": r.get("subtype")}
        if f.suffix == ".md":
            fm, body, err = split_frontmatter(f.read_text(errors="replace"))
            n["fm_error"] = err
            n["fm"] = fm if isinstance(fm, dict) else None
            n["_body"] = strip_code(body)
            n["lines"] = body.count("\n") + 1
        nodes[rel] = n
    skill_path = {}
    for rel, n in nodes.items():
        if n["type"] == "skill":
            skill_path[PurePosixPath(rel).parent.name] = rel
            rec = skills.get(PurePosixPath(rel).parent.name, {})
            n["skill"] = PurePosixPath(rel).parent.name
            n["tier"] = rec.get("tier") or ("spoke" if n.get("subtype") == "bundled" else None)
            n["domain"] = rec.get("domain")
            n["hub"] = rec.get("hub") or (PurePosixPath(rel).parts[1] if n.get("subtype") == "bundled" else None)

    # ---- name resolution (aliases, basenames, skill names)
    names = collections.defaultdict(set)
    for rel, n in nodes.items():
        if not rel.endswith(".md"):
            continue
        stem = PurePosixPath(rel).stem
        if stem != "SKILL":
            names[stem.lower()].add(rel)
        names[rel[:-3].lower()].add(rel)
        for a in ((n.get("fm") or {}).get("aliases") or []):
            names[str(a).lower()].add(rel)
    for s, rel in skill_path.items():
        names[s.lower()].add(rel)
    for rel in nodes:  # non-markdown targets (e.g. .yaml constitutions) resolve by name too
        if not rel.endswith(".md"):
            names[PurePosixPath(rel).stem.lower()].add(rel)
            names[PurePosixPath(rel).name.lower()].add(rel)

    def resolve(target):
        t = target.strip().lower().removesuffix(".md")
        hits = names.get(t) or names.get(t.split("/")[-1])
        return sorted(hits)[0] if hits else None

    # ---- edges
    edges, dangling = [], collections.defaultdict(list)
    for rel, n in nodes.items():
        body = n.get("_body")
        if body is None:
            continue
        for m in WIKI.finditer(body):
            dst = resolve(m.group(1))
            if dst:
                edges.append((rel, dst, "link"))
            elif n["type"] not in ("archive", "template", "session", "adapter"):
                dangling[rel].append(m.group(1))
        for m in MDLINK.finditer(body):
            cand = (PurePosixPath(rel).parent / m.group(1)).as_posix()
            parts = []
            for p in cand.split("/"):
                if p == "..":
                    parts = parts[:-1]
                elif p != ".":
                    parts.append(p)
            cand = "/".join(parts)
            if cand in nodes:
                edges.append((rel, cand, "mdlink"))
        for k, v in (((n.get("fm") or {}).get("relations")) or {}).items():
            for t in (v if isinstance(v, list) else [v]):
                dst = resolve(str(t).strip("[]"))
                if dst:
                    edges.append((rel, dst, f"relation:{k}"))
    for name, rec in skills.items():
        src = skill_path.get(name)
        if not src:
            continue
        for kind, field in (("hub", "hub"), ("prerequisite", "prerequisites"), ("related", "related"), ("governed_by", "governed_by"), ("defers_to", "defers_to")):
            vals = rec.get(field) or []
            for v in ([vals] if isinstance(vals, str) else vals):
                if v in skill_path:
                    edges.append((src, skill_path[v], kind))
    for rel, n in nodes.items():
        if n["type"] == "skill" and n.get("subtype") == "bundled" and n.get("hub") in skill_path:
            edges.append((rel, skill_path[n["hub"]], "hub"))
    route_targets = set()
    for f, key in (("02-shared-references/trigger-routes.json", "routes"), ("02-shared-references/knowledge-hints.json", "hints")):
        for trig, val in (json.loads((ws / f).read_text()).get(key) or {}).items():
            for p in ROUTE_PATH.findall(str(val)):
                if p in nodes:
                    edges.append((f, p, "routes_to")); route_targets.add(p)
    idx = ws / "08-knowledge/_INDEX.md"
    indexed = set()
    for line in idx.read_text(errors="replace").splitlines():
        m = re.match(r"^-\s+\[\[([^\]]+)\]\]", line.strip())
        if m:
            dst = resolve(m.group(1))
            if dst:
                indexed.add(dst)
                if "riggers:" in line:
                    route_targets.add(dst)
    inbound = collections.Counter(d for s, d, k in edges if s != d)

    # ---- oracle reachability
    loaded, hinted = set(), set()
    oracle_rows = [json.loads(l) for l in Path(oracle_file).read_text().splitlines()[1:]]
    for r in oracle_rows:
        loaded.update(r["expect"]["load"])
        loaded.update(r["expect"]["lenses"])
        for h in r["expect"]["route_hits"]:
            for p in ROUTE_PATH.findall(h["hint"]):
                hinted.add(p)

    out_links = collections.defaultdict(set)
    for s, d, k in edges:
        if k in ("link", "mdlink"):
            out_links[s].add(d)
    changed = True
    while changed:  # a spoke is reached when a reached hub links to it or names it in its body
        changed = False
        for rel, n in nodes.items():
            if n["type"] != "skill" or n.get("skill") in loaded:
                continue
            hub = n.get("hub")
            hp = skill_path.get(hub or "")
            if hub in loaded and hp and (rel in out_links[hp] or re.search(r"(?<![\w-])" + re.escape(n["skill"]) + r"(?![\w-])", nodes[hp].get("_body") or "")):
                loaded.add(n["skill"]); changed = True

    # ---- deterministic findings
    F = []

    def add(category, severity, confidence, nodes_, summary, fix, fix_kind, evidence=None, domain=None):
        F.append({"id": f"f-{scan_id}-{len(F) + 1:04d}", "scan": scan_id, "category": category, "severity": severity, "confidence": confidence,
                  "nodes": nodes_, **({"evidence": evidence} if evidence else {}), "summary": summary, "proposed_fix": fix,
                  "fix_kind": fix_kind, "source": "deterministic", "pass": "p0", **({"domain": domain} if domain else {})})

    core = {"skill", "knowledge", "memory", "framework", "reference", "context"}
    for rel, n in sorted(nodes.items()):
        if n["type"] in core and inbound[rel] == 0 and rel not in route_targets and not (n["type"] == "skill" and n.get("skill") in loaded):
            add("orphan", "low", "high", [rel], f"No file links to this {n['type']}, and no route or load chain reaches it.",
                "Link it from its hub, domain or index page, or retire it if it is no longer used.", "edit", domain=n.get("domain"))
    for rel, targets in sorted(dangling.items()):
        add("dangling-link", "medium", "high", [rel], f"{len(targets)} wikilink(s) point at nothing: " + ", ".join(sorted(set(targets))[:6]),
            "Fix the link targets or remove the links.", "edit", evidence=[{"path": rel, "quote": "[[" + t + "]]"} for t in sorted(set(targets))[:3]])
    for name, rec in sorted(skills.items()):
        rel = skill_path.get(name)
        if rel and name not in loaded and rel not in hinted and rel not in route_targets:
            add("unreachable", "medium", "high", [rel], "No request in the routing oracle loads this skill, and no route points at it.",
                "Add trigger phrases, or make it a spoke of a hub that is routed.", "new-trigger", domain=rec.get("domain"))
    spokes_of = collections.Counter(n["hub"] for n in nodes.values() if n["type"] == "skill" and n.get("tier") == "spoke" and n.get("hub"))
    hubs = sorted(name for name, rec in skills.items() if rec.get("tier") == "hub")
    for h in hubs:
        if spokes_of[h] == 0:
            add("wrong-tier", "low", "medium", [skill_path[h]], "This hub has no spokes.",
                "Decide whether it leads an area (and gets spokes), is a command wrapper, or should be a spoke of another hub.", "decide", domain=skills[h].get("domain"))
    for a in hubs:
        for b in hubs:
            if a != b and skills[a].get("domain") == skills[b].get("domain") and len(a) < len(b) and a in b.split("-"):
                add("duplicate", "medium", "medium", [skill_path[a], skill_path[b]], f"Hubs `{a}` and `{b}` look like the same area under two names.",
                    "Pick one as the area's hub and make the other a wrapper or spoke, or merge them.", "merge", domain=skills[a].get("domain"))
    for name, chain in sorted(chains.items()):
        if len(chain) >= 8 and name in skill_path:
            add("token-hotspot", "low", "high", [skill_path[name]], f"Loading this skill pulls a chain of {len(chain)} skills: " + " > ".join(chain),
                "Trim prerequisites to the one or two that matter, or move cross-domain foundations to suggestions.", "edit", domain=skills[name].get("domain"))
    amb = {}
    for r in oracle_rows:
        if r["source"] == "skill-trigger" and r.get("form") == "carrier" and len(r["expect"]["matched"]) >= 4:
            amb[r["term"]] = r["expect"]["matched"]
    for term, matched in sorted(amb.items()):
        add("overlap", "low", "high", [skill_path[m] for m in matched if m in skill_path], f"The trigger `{term}` matches {len(matched)} skills: {', '.join(matched)}.",
            "Keep the phrase on the skill that should own it, and use more specific phrases on the others.", "edit")
    for r in oracle_rows:
        if r["source"] == "edge-case" and not r["expect"]["matched"] and not r["expect"]["route_hits"] and not str(r.get("note") or "").startswith("negative"):
            add("routing-gap", "medium", "high", ["corpus/routing/edge-cases.jsonl"], f"A realistic request routes to nothing: \"{r['utterance']}\".",
                "Find the skill that should handle it and add a trigger phrase (the deep scan proposes which).", "new-trigger",
                evidence=[{"path": "corpus/routing/edge-cases.jsonl", "quote": r["utterance"]}])
    for rel, n in sorted(nodes.items()):
        fm = n.get("fm")
        if n.get("fm_error"):
            add("frontmatter", "high", "high", [rel], "The frontmatter YAML does not parse: " + n["fm_error"], "Quote the value that contains a colon or bracket.", "mechanical")
        if n["type"] == "skill" and fm and len(str(fm.get("description", ""))) > 1024:
            add("description-length", "low", "high", [rel], f"Description is {len(str(fm['description']))} characters; the spec allows 1,024.",
                "Move routing detail into triggers or the body (D53).", "edit", domain=n.get("domain"))
        if n["type"] == "memory" and fm is not None and n.get("subtype") is None and (not fm.get("type") or not fm.get("description")):
            add("frontmatter", "medium", "high", [rel], "Memory entry lacks `type` or `description`.", "Add both.", "edit")
        if n["type"] in ("knowledge",) and rel.endswith(".md") and not PurePosixPath(rel).name.startswith("_"):
            if fm is None and not n.get("fm_error"):
                add("frontmatter", "low", "high", [rel], "Knowledge entry has no frontmatter.", "Add standard knowledge frontmatter.", "mechanical")
            if rel not in indexed and rel not in route_targets:
                add("unreachable", "low", "high", [rel], "Knowledge entry is not listed in 08-knowledge/_INDEX.md, so no index trigger can reach it.",
                    "Add it to the index with trigger phrases.", "new-trigger")
            d = (fm or {}).get("updated") or (fm or {}).get("created")
            try:
                age = (today_d - (d if isinstance(d, datetime.date) else datetime.date.fromisoformat(str(d)))).days
            except (ValueError, TypeError):
                age = None
            if age is not None and age > 120 and str((fm or {}).get("status", "")).lower() not in ("archived", "superseded"):
                add("stale", "info", "medium", [rel], f"Not updated in {age} days.", "Re-check it, then update its date, mark it stale, or refute it with a newer entry.", "decide")
    code_by_proj = collections.Counter(PurePosixPath(rel).parts[1] for rel, n in nodes.items() if n["type"] == "code")
    for proj, c in sorted(code_by_proj.items()):
        add("should-move", "low", "high", [f"07-projects/{proj}/"], f"{c} source-code files live inside the workspace project folder.",
            "Move the code to its own repo under Projects and leave a pointer (workspace rule).", "move")
    tools = [rel for rel, n in nodes.items() if n["type"] == "tool"]
    add("tool-manifest", "low", "high", ["09-tools/"], f"{len(tools)} tool files have no tool.json manifest.", "Add manifests, starting with the validators the harness runs.", "mechanical")

    # ---- packets
    hub_packet = {}
    for p, hs in DESIGN_PACKETS.items():
        for h in hs:
            hub_packet[h] = p
    packets = collections.defaultdict(list)
    for rel, n in sorted(nodes.items()):
        t = n["type"]
        if t == "skill":
            name, dom = n.get("skill"), n.get("domain")
            p = hub_packet.get(name) or hub_packet.get(n.get("hub") or "") or (DOMAIN_PACKETS.get(dom) if dom != "design" else None)
            if n.get("tier") == "cross-cutting":
                p = "p6"
            if p is None:
                p = "p3" if dom == "design" else "p6"
            packets[p].append(rel)
        elif t in ("framework", "context", "nav", "template", "workspace", "route", "surface", "device") or (t == "adapter" and n.get("subtype") == "contract-adapter"):
            packets["p7"].append(rel)
        elif t in ("reference", "memory"):
            packets["p11"].append(rel)
        elif t == "knowledge":
            packets["p8" if PurePosixPath(rel).parts[1] in ("design", "accessibility") else "p10"].append(rel)
        elif t == "project" or t == "tool":
            packets["p9"].append(rel)
    finding_nodes = collections.defaultdict(list)
    for f in F:
        for nd in f["nodes"]:
            finding_nodes[nd].append(f["id"])
    for p, rels in sorted(packets.items(), key=lambda kv: int(kv[0][1:])):
        doc = {"id": p, "title": PACKET_TITLES[p], "scan": scan_id, "workspace": str(ws),
               "nodes": [{"path": r, "type": nodes[r]["type"], "subtype": nodes[r].get("subtype"), "domain": nodes[r].get("domain"),
                          "tier": nodes[r].get("tier"), "hub": nodes[r].get("hub"), "lines": nodes[r].get("lines"),
                          "deterministic_findings": finding_nodes.get(r, [])} for r in rels]}
        (out / "packets" / f"{p}.json").write_text(json.dumps(doc, indent=1) + "\n")

    # ---- write graph, findings, summary
    graph = {"scan": scan_id, "nodes": [{k: v for k, v in n.items() if not k.startswith("_") and k != "fm"} for n in nodes.values()],
             "edges": [{"src": s, "dst": d, "kind": k} for s, d, k in edges]}
    (out / "graph.json").write_text(json.dumps(graph) + "\n")
    (out / "findings-deterministic.jsonl").write_text("".join(json.dumps(f, ensure_ascii=False) + "\n" for f in F))
    cats = collections.Counter(f["category"] for f in F)
    inventory_only = {t: c for t, c in collections.Counter(n["type"] for n in nodes.values()).items()}
    summary = {"scan": scan_id, "nodes": len(nodes), "edges": len(edges), "edge_kinds": dict(collections.Counter(k.split(":")[0] for _, _, k in edges)),
               "deterministic_findings": len(F), "by_category": dict(cats.most_common()),
               "packets": {p: len(r) for p, r in sorted(packets.items())}, "assigned": sum(len(r) for r in packets.values()), "types": inventory_only}
    (out / "summary.json").write_text(json.dumps(summary, indent=1) + "\n")
    print(json.dumps(summary, indent=1))


if __name__ == "__main__":
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    opts = dict(zip(sys.argv[1:][::1], sys.argv[2:])) if False else {}
    scan = sys.argv[sys.argv.index("--scan") + 1] if "--scan" in sys.argv else "t1-4e2b6cf-v1"
    today = sys.argv[sys.argv.index("--today") + 1] if "--today" in sys.argv else "2026-10-14"
    args = [a for i, a in enumerate(sys.argv[1:], 1) if not a.startswith("--") and sys.argv[i - 1] not in ("--scan", "--today")]
    if len(args) != 4:
        sys.exit(__doc__)
    main(*args, scan_id=scan, today=today)
