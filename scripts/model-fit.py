#!/usr/bin/env python3
"""Measure how a workspace fits model v1.

Applies a layout map to every file (coverage), then checks real frontmatter against the
model v1 schemas after only the mechanical migration (add an id, move skill fields under
metadata, comma-join skill lists). Writes a JSON result and prints a summary.

Usage: python3 scripts/model-fit.py <workspace-dir> <layout.json> <out.json>
Needs: jsonschema, pyyaml.
"""
import collections, json, re, secrets, sys
from pathlib import Path, PurePosixPath

import yaml
from jsonschema import Draft202012Validator
from referencing import Registry, Resource

SCHEMAS = Path(__file__).resolve().parent.parent / "schemas" / "v1"
ALPH = "0123456789abcdefghjkmnpqrstvwxyz"


def new_id():
    return "n-" + "".join(secrets.choice(ALPH) for _ in range(8))


def validators():
    pairs, schemas = [], {}
    for f in SCHEMAS.glob("*.schema.json"):
        s = json.loads(f.read_text()); schemas[f.name.removesuffix(".schema.json")] = s
        pairs.append((s["$id"], Resource.from_contents(s)))
    reg = Registry().with_resources(pairs)
    return {k: Draft202012Validator(v, registry=reg) for k, v in schemas.items()}


def frontmatter(path):
    t = path.read_text(errors="replace")
    m = re.match(r"^---\n(.*?)\n---\n", t, re.S)
    if not m:
        return None, None
    try:
        return yaml.safe_load(m.group(1)) or {}, None
    except yaml.YAMLError as e:
        return None, str(e).splitlines()[0]


def to_v3_skill(fm, bundle=None):
    keep = {"name", "description", "license", "compatibility", "allowed-tools"}
    out = {k: fm[k] for k in keep if k in fm}
    if "aliases" in fm:
        out["aliases"] = fm["aliases"] if isinstance(fm["aliases"], list) else [fm["aliases"]]
    md = {"id": new_id()}
    for k, v in fm.items():
        if k in keep or k in ("aliases", "metadata"):
            continue
        if isinstance(v, list):
            v = ", ".join(str(x) for x in v if str(x).strip())
        if v is None or (isinstance(v, str) and not v.strip()):
            continue
        md[k] = str(v) if not isinstance(v, str) else v
    if isinstance(fm.get("metadata"), dict):
        for k, v in fm["metadata"].items():
            if k == "hub" and v is True:
                continue  # legacy flag meaning "this is a hub"; tier already says so
            md[k] = str(v)
    if bundle:
        md.setdefault("tier", "spoke")
        md.setdefault("hub", bundle)
    md["spec_version"] = "3.0"
    out["metadata"] = md
    return out


def jsonable(fm):
    return json.loads(json.dumps(fm, default=str))


def main(ws, layout_file, out_file):
    ws = Path(ws); layout = json.loads(Path(layout_file).read_text())
    rules, excl = layout["layout"], [e["match"] for e in layout.get("exclude", [])]
    V = validators()
    files = [p for p in ws.rglob("*") if p.is_file()]
    by_type, sub_counts, unknown, excluded, mismatch, odd_hub = collections.Counter(), collections.Counter(), [], 0, [], []
    fit = collections.defaultdict(lambda: {"checked": 0, "pass": 0, "no_frontmatter": 0, "yaml_error": 0, "errors": collections.Counter()})
    for p in files:
        rel = PurePosixPath(p.relative_to(ws).as_posix())
        if any(rel.full_match(x) for x in excl):
            excluded += 1; continue
        rule = next((r for r in rules if rel.full_match(r["match"])), None)
        if not rule:
            unknown.append(str(rel)); continue
        t = rule["type"]; by_type[t] += 1; sub_counts[f'{t}/{rule.get("subtype", "-")}'] += 1
        schema = {"skill": "skill", "memory": "memory", "knowledge": "knowledge", "framework": "framework"}.get(t)
        if t == "project" and rule.get("subtype") is None:
            schema = "project"
        if not schema or p.suffix != ".md":
            continue
        fm, err = frontmatter(p)
        f = fit[schema]; f["checked"] += 1
        if err:
            f["yaml_error"] += 1; f["errors"]["yaml: " + err[:70]] += 1; continue
        if fm is None:
            f["no_frontmatter"] += 1; continue
        if t == "skill":
            cand = to_v3_skill(fm, bundle=rel.parts[1] if rule.get("subtype") == "bundled" else None)
            if not re.match(r"^[a-z0-9]+(-[a-z0-9]+)*$", str(cand["metadata"].get("hub", "x"))):
                odd_hub.append((str(rel), cand["metadata"].get("hub")))
        else:
            cand = dict(fm); cand.setdefault("id", new_id())
            if t == "knowledge" and "trigger_words" in cand:
                cand.setdefault("triggers", cand.pop("trigger_words"))
            if t == "framework":
                cand.setdefault("type", "framework")
            if t == "project":
                cand.setdefault("type", "project")
            ft = fm.get("type")
            if ft and t == "memory" and ft not in ("memory", "decision", "fact", "feedback", "reference"):
                mismatch.append((str(rel), ft))
        errs = list(V[schema].iter_errors(jsonable(cand)))
        if not errs:
            f["pass"] += 1
        else:
            for e in errs[:3]:
                path = "/".join(str(x) for x in e.absolute_path)
                f["errors"][(path + ": " if path else "") + re.sub(r"'[^']{40,}'", "'…'", e.message)[:90]] += 1
    total = len(files) - excluded
    res = {"workspace": str(ws), "files": len(files), "excluded": excluded, "typed": sum(by_type.values()), "unknown": len(unknown),
           "coverage_pct": round(100 * sum(by_type.values()) / total, 2) if total else 0,
           "by_type": dict(by_type.most_common()), "by_subtype": dict(sorted(sub_counts.items())), "unknown_sample": unknown[:40],
           "memory_type_mismatch": mismatch, "odd_hub_values": odd_hub,
           "fit": {k: {**{kk: vv for kk, vv in v.items() if kk != "errors"}, "pass_pct": round(100 * v["pass"] / v["checked"], 1) if v["checked"] else 0,
                       "top_errors": v["errors"].most_common(8)} for k, v in fit.items()}}
    Path(out_file).write_text(json.dumps(res, indent=2) + "\n")
    print(f"files {res['files']}, excluded {excluded}, typed {res['typed']}, unknown {res['unknown']}, coverage {res['coverage_pct']}%")
    print("by type:", res["by_type"])
    for k, v in res["fit"].items():
        print(f"fit {k}: {v['pass']}/{v['checked']} pass ({v['pass_pct']}%), no frontmatter {v['no_frontmatter']}, yaml errors {v['yaml_error']}")
        for e, c in v["top_errors"][:5]:
            print(f"    {c:4} {e}")
    if unknown:
        print("unknown sample:", unknown[:15])
    if odd_hub:
        print("hub values that are not skill names:", odd_hub)


if __name__ == "__main__":
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    main(*sys.argv[1:])
