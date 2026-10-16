#!/usr/bin/env python3
"""Exit test E7: the engine's name ledger (`sy names`) against scripts/name-ledger.py.

Both scan the same git-tracked files of the repo (and a vault, when given). This compares, file by
file, the classes and counts, the slot drift and the number of identifiers, then the ledger each
writes: they must be byte-identical. The repo's committed ledger is restored afterwards.

Usage: python3 scripts/names-parity.py <sy-binary> [--vault DIR]
Prints counts and differences (paths only). Exits 1 when anything differs.
"""
import importlib.util
import json
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent


def python_scan(vault):
    spec = importlib.util.spec_from_file_location("name_ledger", REPO / "scripts" / "name-ledger.py")
    nl = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(nl)
    brand, ledger, terms, fact = nl.load()

    class Args:
        pass
    args = Args()
    args.vault = vault
    res = nl.run_scan(args, ledger, terms, fact)
    return {f"{r}:{p}": {"kinds": v["kinds"], "drift": v["drift"], "identifiers": len(v["identifiers"])}
            for (r, p), v in res.items()}


def sy_scan(sy, vault):
    cmd = [sy, "names", str(REPO), "--json"] + (["--vault", vault] if vault else [])
    out = json.loads(subprocess.run(cmd, capture_output=True, text=True, check=True).stdout)
    return {k: {"kinds": v["kinds"], "drift": v["drift"], "identifiers": len(v["identifiers"])} for k, v in out.items()}


def main(sy, vault=None):
    py, rs = python_scan(vault), sy_scan(sy, vault)
    files_ok = py == rs
    print(f"files with appearances: python {len(py)}, sy {len(rs)}")
    for k in sorted(set(py) | set(rs)):
        if py.get(k) != rs.get(k):
            print(f"  differs: {k}\n    python {py.get(k)}\n    sy     {rs.get(k)}")

    ledger = REPO / "brand" / "name-ledger.json"
    committed = ledger.read_bytes()
    extra = ["--vault", vault] if vault else []
    try:
        subprocess.run([sys.executable, str(REPO / "scripts" / "name-ledger.py"), *extra, "--write"],
                       capture_output=True, check=True)
        by_python = ledger.read_bytes()
        subprocess.run([sy, "names", str(REPO), *extra, "--write"], capture_output=True, check=True)
        by_sy = ledger.read_bytes()
    finally:
        ledger.write_bytes(committed)
    write_ok = by_python == by_sy
    print(f"--write output: {'byte-identical' if write_ok else 'DIFFERS'} ({len(by_python)} bytes)")
    print("E7:", "pass" if files_ok and write_ok else "FAIL")
    return 0 if files_ok and write_ok else 1


if __name__ == "__main__":
    a = sys.argv[1:]
    if not a:
        sys.exit(__doc__)
    v = a[a.index("--vault") + 1] if "--vault" in a else None
    sys.exit(main(a[0], v))
