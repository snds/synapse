#!/usr/bin/env python3
"""Build the routing oracle: today's routing answers for a fixed request set.

Runs the workspace's own routers, imported from <brain>/09-tools and reading only
<brain>, for every request:
  - skill-loadset.py load_set(): matched skills, ordered load chain, suggestions, lenses
  - prompt_route.py collect() + followthrough_lines(): the Layer 0 hint lines
The lexical fallback (vault-retrieve.py search) is not part of the oracle; it is a
separate, search-based behavior.

Request sources: every skill trigger, curated route, knowledge hint and knowledge-index
trigger (each bare and inside a fixed carrier sentence), the workspace's own
02-shared-references/skill-routing-cases.jsonl, and corpus/routing/edge-cases.jsonl.

Usage: python3 scripts/build-routing-oracle.py <brain-dir> <out.jsonl> [<summary.json>]
The oracle can contain employer terms from the workspace: write it outside the repo.
"""
import hashlib, importlib.util, json, os, re, sys
from pathlib import Path

CARRIER = "Request for help with: {t}."
REPO = Path(__file__).resolve().parent.parent


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    sys.modules[name] = mod
    spec.loader.exec_module(mod)
    return mod


def sha(path):
    return "sha256:" + hashlib.sha256(path.read_bytes()).hexdigest() if path.exists() else None


def requests(brain, pr):
    reg = json.loads((brain / "03-skills/skills.registry.json").read_text())
    out, seen = [], set()

    def add(src, text, extra=None):
        key = (src, text)
        if key in seen or not text.strip():
            return
        seen.add(key)
        out.append({"source": src, "utterance": text, **(extra or {})})

    def add_trigger(src, term, owner):
        add(src, term, {"form": "bare", "owner": owner})
        add(src, CARRIER.format(t=term), {"form": "carrier", "owner": owner, "term": term})

    for name, rec in sorted((reg.get("skills") or {}).items()):
        for term in pr._trigger_terms(rec.get("triggers")):
            add_trigger("skill-trigger", str(term), name)
    routes = json.loads((brain / "02-shared-references/trigger-routes.json").read_text()).get("routes", {})
    for term in routes:
        add_trigger("curated-route", term, None)
    hints = json.loads((brain / "02-shared-references/knowledge-hints.json").read_text()).get("hints", {})
    for term in hints:
        add_trigger("knowledge-hint", term, None)
    for line in (brain / "08-knowledge/_INDEX.md").read_text(errors="replace").splitlines():
        m = re.match(r"^-\s+\[\[([^\]]+)\]\]", line.strip()); tm = re.search(r"[Tt]riggers:\s*(.+)$", line)
        if m and tm:
            for term in re.findall(r"`([^`]+)`", tm.group(1)):
                add_trigger("index-trigger", term, m.group(1))
    cases = brain / "02-shared-references/skill-routing-cases.jsonl"
    for line in cases.read_text().splitlines():
        if line.strip():
            c = json.loads(line)
            add("workspace-case", c["utterance"], {"case_id": c.get("id"), "expect_skills": c.get("expect_skills", []), "forbid_skills": c.get("forbid_skills", [])})
    for line in (REPO / "corpus/routing/edge-cases.jsonl").read_text().splitlines():
        if line.strip():
            c = json.loads(line)
            add("edge-case", c["utterance"], {"case_id": c["id"], "note": c.get("note")})
    return out


def main(brain, out_path, summary_path=None):
    os.environ["PYTHONDONTWRITEBYTECODE"] = "1"
    sys.dont_write_bytecode = True
    brain = Path(brain).resolve()
    sys.path.insert(0, str(brain / "09-tools"))
    pr = load_module("prompt_route", brain / "09-tools/prompt_route.py")
    sl = load_module("skill_loadset", brain / "09-tools/skill-loadset.py")
    data = sl._load_registry(brain / "03-skills/skills.registry.json")
    carrier_alone = pr.collect(CARRIER.format(t="").strip(" :."), brain)
    assert not carrier_alone.lines, f"carrier sentence routes on its own: {carrier_alone.lines}"
    reqs = requests(brain, pr)
    inputs = {rel: sha(brain / rel) for rel in ["03-skills/skills.registry.json", "02-shared-references/trigger-routes.json",
              "02-shared-references/knowledge-hints.json", "08-knowledge/_INDEX.md", "09-tools/prompt_route.py", "09-tools/skill-loadset.py",
              "02-shared-references/skill-routing-cases.jsonl"]}
    lines = [json.dumps({"oracle": "routing", "version": 1, "brain": str(brain), "carrier": CARRIER, "inputs": inputs, "requests": len(reqs)})]
    for i, r in enumerate(reqs, 1):
        ls = sl.load_set(r["utterance"], data)
        res = pr.collect(r["utterance"], brain)
        follow = pr.followthrough_lines(r["utterance"], res.any_layer0)
        route_hits = [{"trigger": m.group(1), "hint": m.group(2)} for m in (re.match(r"^- \*\*`(.+?)`\*\* → (.*)$", l) for l in res.lines) if m]
        lines.append(json.dumps({"id": f"r{i:05d}", **r, "expect": {
            "matched": ls["matched"], "load": ls["load"], "suggest": ls["suggest"], "lenses": ls["lenses"],
            "route_lines": res.lines, "route_hits": route_hits, "unique": res.unique_count, "any_layer0": res.any_layer0, "followthrough": follow}}, ensure_ascii=False))
    Path(out_path).write_text("\n".join(lines) + "\n")
    digest = hashlib.sha256(Path(out_path).read_bytes()).hexdigest()
    print(f"{len(reqs)} requests -> {out_path} (sha256 {digest[:16]})")
    if summary_path:
        summarize(Path(out_path), Path(summary_path), digest)


def summarize(oracle, out, digest):
    import collections
    rows = [json.loads(l) for l in oracle.read_text().splitlines()[1:]]
    by_src = collections.Counter(r["source"] for r in rows)
    trig = [r for r in rows if r.get("form") == "carrier"]
    skill_trig = [r for r in trig if r["source"] == "skill-trigger"]
    self_reach = sum(1 for r in skill_trig if r["owner"] in r["expect"]["load"])
    dead = [r for r in trig if not r["expect"]["route_lines"] and not r["expect"]["matched"]]
    bare_skipped = sum(1 for r in rows if r.get("form") == "bare" and not r["expect"]["route_lines"])
    ambiguous = [r for r in skill_trig if len(r["expect"]["matched"]) >= 4]
    load_lens = [len(r["expect"]["load"]) for r in rows if r["expect"]["load"]]
    cases = [r for r in rows if r["source"] == "workspace-case"]
    def case_ok(r):
        m = set(r["expect"]["matched"]) | set(r["expect"]["load"])
        return set(r.get("expect_skills") or []) <= m and not (set(r.get("forbid_skills") or []) & m)
    case_pass = sum(1 for r in cases if case_ok(r))
    edge = {r["case_id"]: {"matched": len(r["expect"]["matched"]), "load": len(r["expect"]["load"]), "route_hits": len(r["expect"]["route_hits"])} for r in rows if r["source"] == "edge-case"}
    s = {"oracle_sha256": digest, "requests": len(rows), "by_source": dict(by_src),
         "skill_triggers_carrier": len(skill_trig), "skill_trigger_self_reach": self_reach,
         "carrier_triggers_routing_nothing": len(dead), "bare_triggers_skipped_as_too_short": bare_skipped,
         "skill_triggers_matching_4plus_skills": len(ambiguous),
         "load_set_length": {"requests_with_load": len(load_lens), "mean": round(sum(load_lens) / len(load_lens), 2) if load_lens else 0, "max": max(load_lens) if load_lens else 0},
         "workspace_cases": {"total": len(cases), "pass": case_pass}, "edge_cases": edge}
    out.write_text(json.dumps(s, indent=2) + "\n")
    print(json.dumps({k: v for k, v in s.items() if k != "edge_cases"}, indent=1))


if __name__ == "__main__":
    if len(sys.argv) not in (3, 4):
        sys.exit(__doc__)
    main(*sys.argv[1:])
