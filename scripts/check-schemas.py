#!/usr/bin/env python3
"""Check the model v1 schemas.

1. Every schema is itself a valid JSON Schema (draft 2020-12).
2. Every examples/<schema>.valid*.json passes, and every <schema>.invalid*.json fails.
3. Every committed data file in DATA passes its schema.

Usage: python3 scripts/check-schemas.py   (needs the jsonschema package)
Exit 0 when everything behaves as expected.
"""
import json
import sys
from pathlib import Path

from jsonschema import Draft202012Validator
from referencing import Registry, Resource

ROOT = Path(__file__).resolve().parent.parent / "schemas" / "v1"
# Committed data files and the schema each must pass.
DATA = {"catalog/surfaces.json": "surface-catalog", "catalog/standards.json": "standards",
        "brand/brand.json": "brand", "brand/name-ledger.json": "name-ledger",
        **{f"docs/model/dialects/{d}.dialect.json": "dialect"
           for d in ("layered", "para", "zettelkasten", "neutral")},
        "catalog/starter/sources.json": "starter-sources",
        "templates/defaults/defaults.json": "starter-defaults",
        **{str(p.relative_to(Path(__file__).resolve().parent.parent)): "starter-persona"
           for p in sorted((Path(__file__).resolve().parent.parent / "catalog/starter/personas").glob("*.json"))}}


def load_registry():
    schemas, pairs = {}, []
    for f in sorted(ROOT.glob("*.schema.json")):
        s = json.loads(f.read_text())
        Draft202012Validator.check_schema(s)
        schemas[f.name.removesuffix(".schema.json")] = s
        pairs.append((s["$id"], Resource.from_contents(s)))
    return schemas, Registry().with_resources(pairs)


def main():
    schemas, registry = load_registry()
    print(f"{len(schemas)} schemas are valid JSON Schema")
    failures = 0
    for ex in sorted((ROOT / "examples").glob("*.json")):
        name, _, kind = ex.name.removesuffix(".json").partition(".")
        validator = Draft202012Validator(schemas[name], registry=registry)
        errors = list(validator.iter_errors(json.loads(ex.read_text())))
        expect_valid = kind.startswith("valid")
        ok = (not errors) if expect_valid else bool(errors)
        failures += not ok
        detail = "" if ok else (" | " + "; ".join(e.message[:90] for e in errors[:2]) if errors else " | unexpectedly valid")
        print(f"{'ok ' if ok else 'BAD'} {ex.name}{'' if expect_valid else '  (rejected as expected: ' + errors[0].message[:70] + ')' if ok else ''}{detail}")
    print("all examples behave as expected" if not failures else f"{failures} example(s) misbehaved")
    for rel, name in DATA.items():
        errors = list(Draft202012Validator(schemas[name], registry=registry).iter_errors(json.loads((ROOT.parent.parent / rel).read_text())))
        failures += bool(errors)
        print(f"{'ok ' if not errors else 'BAD'} {rel}" + ("" if not errors else " | " + "; ".join(e.message[:90] for e in errors[:2])))
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
