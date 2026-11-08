#!/usr/bin/env python3
"""
leftovers.py — exit test S12's check: what the app left on this computer outside its data folder.

Run it after uninstalling (Stage 2 item 16). It only reads. It lists:

  autostart   the launch agent (Mac) or the logon task (Windows)
  identity    the notifications' AppUserModelID in the registry (Windows)
  app files   anything named for the app's identifiers in the system's per-user folders:
              preferences, caches, saved window state, the web view's storage (WebKit on the Mac,
              WebView2 on Windows), HTTP storage, logs
  data        the data folder itself, reported apart: keeping it is your choice (S12 counts only
              what's outside it)

Exit 0 when nothing is left outside the data folder, 1 when something is.

Usage:
    python3 scripts/leftovers.py            # this computer
    python3 scripts/leftovers.py --json
    python3 scripts/leftovers.py --home DIR # a different home folder (the self-test uses one)
    python3 scripts/leftovers.py --self-test
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

# Identifiers never carry the app's name (D37): the bundle ID and its service's.
BUNDLE_ID = "design.snds.sy"
LABEL = "design.snds.sy.service"


def mac_places(home: Path) -> tuple[list[Path], Path]:
    lib = home / "Library"
    candidates = [
        lib / "LaunchAgents" / f"{LABEL}.plist",
        lib / "Preferences" / f"{BUNDLE_ID}.plist",
        lib / "Preferences" / f"{LABEL}.plist",
        lib / "Caches" / BUNDLE_ID,
        lib / "Caches" / LABEL,
        lib / "Saved Application State" / f"{BUNDLE_ID}.savedState",
        lib / "WebKit" / BUNDLE_ID,
        lib / "HTTPStorages" / BUNDLE_ID,
        lib / "HTTPStorages" / f"{BUNDLE_ID}.binarycookies",
        lib / "Logs" / BUNDLE_ID,
    ]
    return candidates, lib / "Application Support" / BUNDLE_ID


def windows_places(home: Path) -> tuple[list[Path], Path]:
    local = Path(os.environ.get("LOCALAPPDATA", home / "AppData" / "Local"))
    roaming = Path(os.environ.get("APPDATA", home / "AppData" / "Roaming"))
    candidates = [local / BUNDLE_ID, roaming / BUNDLE_ID, local / "Temp" / BUNDLE_ID]
    return candidates, local / "snds" / "sy"


def windows_task() -> bool:
    """Whether the logon task is still registered."""
    try:
        r = subprocess.run(["schtasks", "/Query", "/TN", LABEL], capture_output=True, text=True, timeout=20)
    except (OSError, subprocess.TimeoutExpired):
        return False
    return r.returncode == 0


# Where the service registers its identity for notifications (crates/sy-os/src/toast.rs).
APP_ID_KEY = rf"HKCU\Software\Classes\AppUserModelId\{BUNDLE_ID}"


def windows_app_id() -> bool:
    """Whether the notifications' AppUserModelID is still registered."""
    try:
        r = subprocess.run(["reg", "query", APP_ID_KEY], capture_output=True, text=True, timeout=20)
    except (OSError, subprocess.TimeoutExpired):
        return False
    return r.returncode == 0


def find(home: Path, system: str) -> dict:
    if system == "windows":
        candidates, data = windows_places(home)
    else:
        candidates, data = mac_places(home)
    left = [str(p) for p in candidates if p.exists()]
    if system == "windows" and windows_task():
        left.insert(0, f"logon task {LABEL}")
    if system == "windows" and windows_app_id():
        left.insert(0, f"registry key {APP_ID_KEY}")
    return {"left": left, "data_folder": str(data), "data_kept": data.exists()}


def self_test() -> int:
    with tempfile.TemporaryDirectory() as d:
        home = Path(d)
        clean = find(home, "mac")
        assert clean["left"] == [] and not clean["data_kept"], clean
        (home / "Library" / "LaunchAgents").mkdir(parents=True)
        (home / "Library" / "LaunchAgents" / f"{LABEL}.plist").write_text("x")
        (home / "Library" / "WebKit" / BUNDLE_ID).mkdir(parents=True)
        (home / "Library" / "Application Support" / BUNDLE_ID).mkdir(parents=True)
        dirty = find(home, "mac")
        assert len(dirty["left"]) == 2, dirty
        assert dirty["data_kept"], "the data folder is reported apart"
        assert all("Application Support" not in p for p in dirty["left"])
    print("leftovers self-test: ok")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--home", type=Path, default=Path.home())
    ap.add_argument("--self-test", action="store_true")
    args = ap.parse_args()
    if args.self_test:
        return self_test()
    system = "windows" if sys.platform == "win32" else "mac"
    found = find(args.home, system)
    if args.json:
        print(json.dumps(found, indent=2))
    else:
        for p in found["left"]:
            print(f"left: {p}")
        kept = "kept" if found["data_kept"] else "gone"
        print(f"data folder ({kept}): {found['data_folder']}")
        print("S12: " + ("pass — nothing outside the data folder" if not found["left"] else f"fail — {len(found['left'])} left"))
    return 1 if found["left"] else 0


if __name__ == "__main__":
    sys.exit(main())
