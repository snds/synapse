#!/usr/bin/env python3
"""Assemble a deep scan (protocol: docs/stage-0/scan-protocol-v1.md, stage C).

Reads <scan-dir>/packets/*.json, the pass results in <scan-dir>/passes/pN.json (each one the
JSON object a pass returned), and findings-deterministic.jsonl. Then:
  - verifies each pass's coverage ledger covers its packet exactly once (100% or it fails)
  - normalizes agent findings (ids, scan, source, pass), trims over-long fields, validates
    every finding against schemas/v1/finding.schema.json
  - merges duplicates (same category and same set of nodes; the higher severity wins)
  - writes findings-all.jsonl, ledger-all.jsonl, coverage.json, areas.json, assembly.json

Usage: python3 scripts/scan-assemble.py <scan-dir> [--scan ID]
Needs: jsonschema (for validation).
"""
import collections
import json
import sys
from pathlib import Path

from jsonschema import Draft202012Validator
from referencing import Registry, Resource

SCHEMAS = Path(__file__).resolve().parent.parent / "schemas" / "v1"
SEV = {"critical": 4, "high": 3, "medium": 2, "low": 1, "info": 0}
FIX_KINDS = {"mechanical", "edit", "merge", "split", "retire", "new-trigger", "move", "decide"}
# Synonyms passes used for fix kinds, mapped to the schema's names. Anything else becomes "decide".
FIX_KIND_MAP = {"add": "edit", "retier": "edit", "rename": "edit", "reroute": "edit", "create": "edit", "decision": "decide",
                "archive": "retire", "delete": "retire", "remove": "retire", "relocate": "move", "trigger": "new-trigger"}


def validator(name):
    pairs = []
    for f in SCHEMAS.glob("*.schema.json"):
        s = json.loads(f.read_text())
        pairs.append((s["$id"], Resource.from_contents(s)))
    reg = Registry().with_resources(pairs)
    return Draft202012Validator(json.loads((SCHEMAS / f"{name}.schema.json").read_text()), registry=reg)


def main(scan_dir, scan_id):
    d = Path(scan_dir)
    fv, lv = validator("finding"), validator("ledger-entry")
    cats = set(json.loads((SCHEMAS / "finding.schema.json").read_text())["properties"]["category"]["enum"])
    det = [json.loads(l) for l in (d / "findings-deterministic.jsonl").read_text().splitlines() if l.strip()]
    retracted = {r["id"]: r for r in (json.loads((d / "retractions.json").read_text()) if (d / "retractions.json").exists() else [])}
    det_retracted = [dict(f, retraction=retracted[f["id"]]["reason"]) for f in det if f["id"] in retracted]
    det = [f for f in det if f["id"] not in retracted]
    packets = {p.stem: json.loads(p.read_text()) for p in sorted((d / "packets").glob("p*.json"))}
    passes = {p.stem: json.loads(p.read_text()) for p in sorted((d / "passes").glob("p*.json"))}
    coverage, ledger_all, agent_findings, problems, areas = {}, [], [], [], {}
    for pid, packet in sorted(packets.items(), key=lambda kv: int(kv[0][1:])):
        want = [n["path"] for n in packet["nodes"]]
        res = passes.get(pid)
        if res is None:
            coverage[pid] = {"status": "missing", "assigned": len(want)}
            continue
        led = res.get("ledger") or []
        seen = collections.Counter(e.get("path") for e in led)
        missing = [p for p in want if seen[p] == 0]
        extra = [p for p in seen if p not in set(want)]
        dup = [p for p, c in seen.items() if c > 1]
        status = collections.Counter(e.get("status") for e in led if e.get("path") in set(want))
        coverage[pid] = {"assigned": len(want), "covered": len(want) - len(missing), "missing": missing[:20], "missing_count": len(missing),
                         "extra": extra[:10], "duplicates": dup[:10], "by_status": dict(status),
                         "complete": not missing}
        for e in led:
            e = {"path": e.get("path"), "pass": pid, "status": e.get("status"), **({"reason": e["reason"]} if e.get("reason") else {}),
                 **({"findings": e["findings"]} if isinstance(e.get("findings"), int) else {})}
            errs = list(lv.iter_errors(e))
            if errs:
                problems.append(f"{pid} ledger {e['path']}: {errs[0].message[:80]}")
            ledger_all.append(e)
        for f in res.get("findings") or []:
            f = {k: v for k, v in f.items() if k not in ("id", "scan", "source", "pass")}
            if f.get("category") not in cats:
                f["summary"] = f"[{f.get('category')}] " + str(f.get("summary", ""))
                f["category"] = "other"
            fk = FIX_KIND_MAP.get(f.get("fix_kind"), f.get("fix_kind"))
            if fk not in FIX_KINDS:
                fk = "decide"
            f["fix_kind"] = fk
            f["summary"] = str(f.get("summary", ""))[:400]
            f["proposed_fix"] = str(f.get("proposed_fix", ""))[:600]
            for ev in f.get("evidence") or []:
                ev["quote"] = str(ev.get("quote", ""))[:300]
                if not isinstance(ev.get("line"), int) or ev.get("line", 0) < 1:
                    ev.pop("line", None)
            f["_pass"] = pid
            agent_findings.append(f)
        a = res.get("areas")
        if a:
            areas[pid] = a
    # merge duplicates among agent findings, then number them after the deterministic ones
    merged = {}
    for f in agent_findings:
        key = (f.get("category"), tuple(sorted(f.get("nodes") or [])))
        if key in merged:
            old = merged[key]
            if SEV.get(f.get("severity"), 0) > SEV.get(old.get("severity"), 0):
                f["evidence"] = (f.get("evidence") or []) + (old.get("evidence") or [])
                merged[key] = f
            else:
                old["evidence"] = (old.get("evidence") or []) + (f.get("evidence") or [])
        else:
            merged[key] = f
    out = list(det)
    n = len(det) + len(det_retracted)
    for f in merged.values():
        n += 1
        pid = f.pop("_pass")
        f["evidence"] = (f.get("evidence") or [])[:6]
        nf = {"id": f"f-{scan_id}-{n:04d}", "scan": scan_id, **f, "source": "agent", "pass": pid}
        errs = list(fv.iter_errors(nf))
        if errs:
            problems.append(f"{nf['id']} ({pid}): {errs[0].message[:100]}")
        out.append(nf)
    (d / "findings-retracted.jsonl").write_text("".join(json.dumps(f, ensure_ascii=False) + "\n" for f in det_retracted))
    (d / "findings-all.jsonl").write_text("".join(json.dumps(f, ensure_ascii=False) + "\n" for f in out))
    (d / "ledger-all.jsonl").write_text("".join(json.dumps(e, ensure_ascii=False) + "\n" for e in ledger_all))
    (d / "coverage.json").write_text(json.dumps(coverage, indent=1) + "\n")
    (d / "areas.json").write_text(json.dumps(areas, indent=1, ensure_ascii=False) + "\n")
    by_cat = collections.Counter(f["category"] for f in out)
    by_sev = collections.Counter(f["severity"] for f in out)
    by_src = collections.Counter(f["source"] for f in out)
    summary = {"scan": scan_id, "passes_received": sorted(passes), "passes_complete": [p for p, c in coverage.items() if c.get("complete")],
               "assigned": sum(c["assigned"] for c in coverage.values()), "covered": sum(c.get("covered", 0) for c in coverage.values()),
               "findings": len(out), "retracted": len(det_retracted), "agent_findings_raw": len(agent_findings), "agent_findings_merged": len(merged),
               "by_source": dict(by_src), "by_severity": dict(by_sev), "by_category": dict(by_cat.most_common()), "problems": problems[:40], "problem_count": len(problems)}
    (d / "assembly.json").write_text(json.dumps(summary, indent=1) + "\n")
    print(json.dumps(summary, indent=1))
    return 0 if all(c.get("complete") for c in coverage.values()) and not problems else 1


if __name__ == "__main__":
    args = [a for i, a in enumerate(sys.argv[1:], 1) if not a.startswith("--") and sys.argv[i - 1] != "--scan"]
    scan = sys.argv[sys.argv.index("--scan") + 1] if "--scan" in sys.argv else "t1-4e2b6cf-v1"
    if len(args) != 1:
        sys.exit(__doc__)
    sys.exit(main(args[0], scan))
