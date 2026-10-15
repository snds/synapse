#!/usr/bin/env python3
"""Probe this machine against the surface catalog (Stage 0, item 7).

Checks which surfaces are installed and which catalog read locations exist here.
Safety: it never opens a config file. It only asks whether a path exists (and its size),
looks a command up on PATH, reads an app bundle's own Info.plist for its version, and,
with --endpoints, tries a TCP connect to a localhost port without sending or reading data.

Results name installed apps and versions, which are machine details, so they are written
only to --out (default ~/Projects/synapse-sandbox/), never to the repo. With --apply, the
catalog gets verified.<os> = true on user and managed locations found on a detected surface.
A location that is not found is left as it was: not found is not proof the app doesn't read it.
Project locations are reported as "in use" for the given --project roots and never set verified.

Usage: python3 scripts/surface-probe.py [--project DIR ...] [--endpoints] [--apply] [--out DIR]
"""
import argparse
import datetime
import glob
import json
import os
import platform
import plistlib
import shutil
import socket
import sys
from pathlib import Path
from urllib.parse import urlparse

ROOT = Path(__file__).resolve().parent.parent
CATALOG = ROOT / "catalog" / "surfaces.json"
OS = {"Darwin": "macos", "Windows": "windows", "Linux": "linux"}[platform.system()]
APP_DIRS = ["/Applications", "~/Applications"]
EXT_DIRS = ["~/.vscode/extensions", "~/.vscode-insiders/extensions", "~/.cursor/extensions", "~/.windsurf/extensions"]


def here(entry):
    return entry.get("os", "any") in ("any", OS)


def expand(p):
    return Path(os.path.expandvars(os.path.expanduser(p)))


def app_version(app_path):
    try:
        with open(app_path / "Contents" / "Info.plist", "rb") as f:
            return plistlib.load(f).get("CFBundleShortVersionString")
    except (OSError, plistlib.InvalidFileException, ValueError):
        return None


def port_open(url):
    u = urlparse(url)
    if u.hostname not in ("localhost", "127.0.0.1", "::1"):
        return None  # only ever probe this machine
    try:
        with socket.create_connection((u.hostname, u.port or 80), timeout=0.5):
            return True
    except OSError:
        return False


def detect(rule, endpoints):
    if "app" in rule:
        for d in APP_DIRS:
            p = expand(d) / rule["app"]
            if p.is_dir():
                return {"found": True, "version": app_version(p)}
        return {"found": False}
    if "command" in rule:
        return {"found": shutil.which(rule["command"]) is not None}
    if "path" in rule or "exe" in rule:
        return {"found": expand(rule.get("path") or rule["exe"]).exists()}
    if "extension" in rule:
        hits = [h for d in EXT_DIRS for h in glob.glob(str(expand(d) / (rule["extension"].lower() + "-*")))]
        return {"found": bool(hits), "hosts": sorted({Path(h).parent.parent.name for h in hits})}
    if "endpoint" in rule:
        return {"found": port_open(rule["endpoint"])} if endpoints else {"found": None, "skipped": "use --endpoints"}
    return {"found": None}


def location(p):
    """Existence and size only. Never opens the file."""
    if not p.exists():
        return {"exists": False}
    if p.is_dir():
        return {"exists": True, "dir": True, "entries": len(os.listdir(p))}
    return {"exists": True, "bytes": p.stat().st_size}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--catalog", default=str(CATALOG))
    ap.add_argument("--project", action="append", default=[])
    ap.add_argument("--endpoints", action="store_true")
    ap.add_argument("--apply", action="store_true")
    ap.add_argument("--out", default="~/Projects/synapse-sandbox")
    a = ap.parse_args()
    cat = json.loads(Path(a.catalog).read_text())
    results, newly = [], 0
    for s in cat["surfaces"]:
        det = [{"rule": r, **detect(r, a.endpoints)} for r in s.get("detect", []) if here(r)]
        detected = any(d["found"] for d in det)
        locs = []
        for r in s.get("reads", []):
            if not here(r) or r["format"] == "app-ui":
                continue
            if r["level"] == "project":
                for proj in a.project:
                    info = location(expand(proj) / r["path"])
                    if info["exists"]:
                        locs.append({"level": "project", "path": r["path"], "in_use": True, **info})
                continue
            info = location(expand(r["path"]))
            if r.get("limit_bytes") and info.get("bytes"):
                info["over_limit"] = info["bytes"] > r["limit_bytes"]
            locs.append({"level": r["level"], "path": r["path"], **info})
            if a.apply and detected and info["exists"] and not r.get("verified", {}).get(OS):
                r.setdefault("verified", {})[OS] = True
                newly += 1
        results.append({"id": s["id"], "detected": detected, "detect": det, "locations": locs})
    stamp = datetime.date.today().isoformat()
    out = expand(a.out)
    out.mkdir(parents=True, exist_ok=True)
    out_file = out / f"surface-probe-{OS}-{stamp}.json"
    out_file.write_text(json.dumps({"os": OS, "date": stamp, "endpoints": a.endpoints, "projects": a.project,
                                    "results": results}, indent=1) + "\n")
    if a.apply and newly:
        Path(a.catalog).write_text(json.dumps(cat, indent=1, ensure_ascii=False) + "\n")
    user_locs = [l for r in results for l in r["locations"] if l["level"] != "project"]
    print(json.dumps({"os": OS, "surfaces": len(results), "detected": sum(r["detected"] for r in results),
                      "user_or_managed_locations_checked": len(user_locs),
                      "found": sum(l["exists"] for l in user_locs),
                      "project_locations_in_use": sum(1 for r in results for l in r["locations"] if l["level"] == "project"),
                      "over_limit": [l["path"] for l in user_locs if l.get("over_limit")],
                      "newly_verified": newly, "results_file": str(out_file)}, indent=1))
    return 0


if __name__ == "__main__":
    sys.exit(main())
