#!/usr/bin/env python3
"""
s2-roundtrip.py — exit test S2's test vault: Obsidian, its Linter and the app all writing to the
same files, and nothing changed that nobody meant to change (docs/stage-2/STAGE-2.md).

  make      copies the T1b snapshot to a writable test vault and records every file's hash. Never
            your own workspace: the copy is the vault Obsidian and the app open for the session.
  point     points the app's service at the test vault (its settings.json), keeping what was there.
            Quit the service first; start it again after.
  restore   puts the settings back as they were. Quit the service first; start it again after.
  compare   after the session: every file added, removed or changed since `make`, minus the edits
            you meant (--intended), and saves the result beside the vault for the scorecard.

Obsidian's own folder (.obsidian/) and the operating system's litter (.DS_Store) don't count.
The pass: 0 files changed outside the intended edits.

Usage:
    python3 scripts/s2-roundtrip.py make --from ~/Projects/synapse-sandbox/t1b-workspace@0f46578 \\
        --to ~/Projects/synapse-sandbox/s2-vault
    python3 scripts/s2-roundtrip.py point ~/Projects/synapse-sandbox/s2-vault
    python3 scripts/s2-roundtrip.py restore ~/Projects/synapse-sandbox/s2-vault
    python3 scripts/s2-roundtrip.py compare ~/Projects/synapse-sandbox/s2-vault \\
        --intended notes/a.md --intended notes/b.md
    python3 scripts/s2-roundtrip.py --self-test
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import stat
import sys
import tempfile
from datetime import datetime, timezone
from pathlib import Path

IGNORED_DIRS = {".obsidian", ".git", ".trash"}
IGNORED_FILES = {".DS_Store"}


def hashes(root: Path) -> dict[str, str]:
    out = {}
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = [d for d in dirnames if d not in IGNORED_DIRS]
        for name in filenames:
            if name in IGNORED_FILES:
                continue
            p = Path(dirpath) / name
            if p.is_symlink():
                continue
            out[p.relative_to(root).as_posix()] = hashlib.sha256(p.read_bytes()).hexdigest()
    return out


def manifest_path(vault: Path) -> Path:
    return vault.parent / f"{vault.name}.before.json"


def result_path(vault: Path) -> Path:
    return vault.parent / f"{vault.name}.result.json"


def settings_file() -> Path:
    """The service's settings.json: its data folder, as `directories` names it (design / snds / sy)."""
    if sys.platform == "darwin":
        return Path.home() / "Library" / "Application Support" / "design.snds.sy" / "settings.json"
    if sys.platform == "win32":
        return Path(os.environ["LOCALAPPDATA"]) / "snds" / "sy" / "data" / "settings.json"
    return Path(os.environ.get("XDG_DATA_HOME", Path.home() / ".local" / "share")) / "sy" / "settings.json"


def saved_path(vault: Path) -> Path:
    return vault.parent / f"{vault.name}.settings-before.json"


def point(vault: Path, settings: Path) -> int:
    if saved_path(vault).exists():
        print(f"already pointed at {vault}: run restore first", file=sys.stderr)
        return 1
    had = settings.read_text() if settings.exists() else None
    saved_path(vault).write_text(json.dumps({"settings": str(settings), "text": had}))
    data = json.loads(had) if had else {}
    data["workspace"] = str(vault)
    settings.parent.mkdir(parents=True, exist_ok=True)
    settings.write_text(json.dumps(data, indent=2))
    print(f"The service will open {vault} when it starts. Quit it from its menu if it's running, then start it.")
    return 0


def restore(vault: Path) -> int:
    if not saved_path(vault).exists():
        print("nothing to restore: point wasn't run for this vault", file=sys.stderr)
        return 1
    saved = json.loads(saved_path(vault).read_text())
    settings = Path(saved["settings"])
    if saved["text"] is None:
        settings.unlink(missing_ok=True)
    else:
        settings.write_text(saved["text"])
    saved_path(vault).unlink()
    print("Settings are as they were. Quit the service and start it again to open your workspace.")
    return 0


def make(src: Path, dst: Path) -> int:
    if dst.exists():
        print(f"{dst} exists already; pick another --to, or remove it first", file=sys.stderr)
        return 1
    shutil.copytree(src, dst, symlinks=True)
    # The snapshot is read-only; the test vault is written to.
    for dirpath, dirnames, filenames in os.walk(dst):
        for name in dirnames + filenames:
            p = Path(dirpath) / name
            if not p.is_symlink():
                p.chmod(p.stat().st_mode | stat.S_IWUSR)
    Path(dst).chmod(Path(dst).stat().st_mode | stat.S_IWUSR)
    before = hashes(dst)
    manifest_path(dst).write_text(json.dumps({"from": str(src), "made": datetime.now(timezone.utc).isoformat(), "files": before}))
    print(f"test vault: {dst} ({len(before)} files). Open it in Obsidian with your usual Linter settings, point the app at it, and run the session.")
    return 0


def compare(vault: Path, intended: list[str]) -> int:
    before = json.loads(manifest_path(vault).read_text())["files"]
    now = hashes(vault)
    added = sorted(set(now) - set(before))
    removed = sorted(set(before) - set(now))
    changed = sorted(p for p in set(before) & set(now) if before[p] != now[p])
    touched = added + removed + changed
    meant = set(intended)
    unexpected = [p for p in touched if p not in meant]
    result = {
        "compared": datetime.now(timezone.utc).isoformat(),
        "files": len(now),
        "added": len(added), "removed": len(removed), "changed": len(changed),
        "intended": len(meant), "unexpected": len(unexpected),
        "pass": not unexpected,
    }
    result_path(vault).write_text(json.dumps({**result, "unexpected_paths": unexpected}, indent=2))
    for p in unexpected:
        kind = "added" if p in added else "removed" if p in removed else "changed"
        print(f"unexpected ({kind}): {p}")
    missing = sorted(meant - set(touched))
    for p in missing:
        print(f"note: an intended edit didn't change anything: {p}")
    print(f"S2: {'pass' if result['pass'] else 'fail'} — {len(unexpected)} file(s) changed outside the intended edits "
          f"({len(changed)} changed, {len(added)} added, {len(removed)} removed in all)")
    return 0 if result["pass"] else 1


def self_test() -> int:
    with tempfile.TemporaryDirectory() as d:
        src = Path(d) / "snap"
        (src / "notes").mkdir(parents=True)
        (src / "notes" / "a.md").write_text("a\n")
        (src / "notes" / "b.md").write_text("b\n")
        for p in (src / "notes" / "a.md", src / "notes" / "b.md", src / "notes", src):
            p.chmod(0o555 if p.is_dir() else 0o444)
        vault = Path(d) / "vault"
        assert make(src, vault) == 0
        assert make(src, vault) == 1, "never over an existing vault"
        (vault / "notes" / "a.md").write_text("a, edited\n")
        (vault / ".obsidian").mkdir()
        (vault / ".obsidian" / "workspace.json").write_text("{}")
        assert compare(vault, ["notes/a.md"]) == 0, "the intended edit and Obsidian's folder don't count"
        (vault / "notes" / "b.md").write_text("b, rewritten by someone\n")
        assert compare(vault, ["notes/a.md"]) == 1, "an unintended change fails"
        r = json.loads(result_path(vault).read_text())
        assert r["unexpected"] == 1 and r["unexpected_paths"] == ["notes/b.md"], r
        # point and restore leave the settings exactly as they were, with or without a file.
        for before in (None, '{\n  "region": "en-GB"\n}'):
            settings = Path(d) / "data" / "settings.json"
            if before is None:
                settings.unlink(missing_ok=True)
            else:
                settings.parent.mkdir(parents=True, exist_ok=True)
                settings.write_text(before)
            assert point(vault, settings) == 0
            assert json.loads(settings.read_text())["workspace"] == str(vault)
            assert point(vault, settings) == 1, "never twice"
            assert restore(vault) == 0
            assert (settings.read_text() if settings.exists() else None) == before
        for p in (src / "notes" / "a.md", src / "notes" / "b.md", src / "notes", src):
            p.chmod(0o755 if p.is_dir() else 0o644)
    print("s2-roundtrip self-test: ok")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--self-test", action="store_true")
    sub = ap.add_subparsers(dest="cmd")
    m = sub.add_parser("make")
    m.add_argument("--from", dest="src", type=Path, required=True)
    m.add_argument("--to", dest="dst", type=Path, required=True)
    for name in ("point", "restore"):
        sub.add_parser(name).add_argument("vault", type=Path)
    c = sub.add_parser("compare")
    c.add_argument("vault", type=Path)
    c.add_argument("--intended", action="append", default=[])
    args = ap.parse_args()
    if args.self_test:
        return self_test()
    if args.cmd == "make":
        return make(args.src.expanduser().resolve(), args.dst.expanduser().resolve())
    if args.cmd == "point":
        return point(args.vault.expanduser().resolve(), settings_file())
    if args.cmd == "restore":
        return restore(args.vault.expanduser().resolve())
    if args.cmd == "compare":
        return compare(args.vault.expanduser().resolve(), args.intended)
    ap.print_help()
    return 2


if __name__ == "__main__":
    sys.exit(main())
