#!/usr/bin/env python3
"""A dry run of the release path, with no build and nothing published (the unified updates
proposal, U1 and U4; decision D198).

    python3 scripts/release-dry-run.py <kit checkout> [--tauri "<Tauri CLI command>"]

The app updates from the Mac's own rebuild until the paid Apple membership (D198), so no job
publishes it yet. This keeps the shared release scripts working against this repo until then. It
runs on Linux in a few seconds:

1. the kit's own script tests (`release/test_release.py`);
2. the version a push would get, `<x.y.z>-main.<commit time, UTC>`, from tauri.conf.json and the
   commit, as the kit's workflow works it out;
3. the kit's `release/stamp-version.py` on a copy of this repo's tracked files, then checks the
   version reached tauri.conf.json, the workspace, and every one of its crates in Cargo.lock, and
   that `cargo metadata --locked` still agrees (so a locked build would);
4. with --tauri: a stand-in installer signed with a throwaway key made here, the signature
   checked against that key, and the kit's `release/write-manifest.py` writing the `latest.json`
   a publish would upload, with the never-backwards check. The command is the app's Tauri CLI,
   for example `node_modules/.bin/tauri`, run from `app/`.

The kit checkout is `snds/app-updates` at the commit `app/src-tauri/Cargo.toml` pins; a different
commit is refused. Nothing in this checkout is changed. No real key is read.
"""

import argparse
import base64
import hashlib
import json
import os
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
TAURI_DIR = "app/src-tauri"
APP = "sy"
PIN = re.compile(r'snds-app-updates\s*=\s*\{[^}]*\brev\s*=\s*"([0-9a-f]{40})"')


class Failed(Exception):
    pass


def run(args, cwd, **kw):
    done = subprocess.run(args, cwd=cwd, text=True, capture_output=True, **kw)
    if done.returncode != 0:
        raise Failed(f"`{' '.join(map(str, args))}` failed:\n{done.stdout}{done.stderr}")
    return done.stdout


def pinned_commit():
    m = PIN.search((REPO / TAURI_DIR / "Cargo.toml").read_text())
    if not m:
        raise Failed(f"{TAURI_DIR}/Cargo.toml doesn't pin snds-app-updates by commit")
    return m.group(1)


def check_kit(kit: Path):
    """The scripts that run are the ones the app's crate is pinned to."""
    want = pinned_commit()
    have = run(["git", "rev-parse", "HEAD"], kit).strip()
    if have != want:
        raise Failed(f"the kit checkout is at {have}, but {TAURI_DIR}/Cargo.toml pins {want}")
    print(f"kit: snds/app-updates at {want[:7]}, the commit the app pins")


def workflow_pins():
    """Every kit pin in ci.yml is the commit the crate pins."""
    want = pinned_commit()
    text = (REPO / ".github/workflows/ci.yml").read_text()
    pins = re.findall(r"snds/app-updates/[^@\s]+@([0-9a-f]+)", text)
    pins += re.findall(r"repository:\s*snds/app-updates\s*\n\s*ref:\s*([0-9a-f]+)", text)
    pins += re.findall(r"(?m)^\s*kit-ref:\s*([0-9a-f]+)\s*$", text)
    if not pins:
        raise Failed("ci.yml names no kit commit")
    wrong = sorted({p for p in pins if p != want})
    if wrong:
        raise Failed(f"ci.yml pins the kit at {wrong}, but {TAURI_DIR}/Cargo.toml pins {want}")
    print(f"ci.yml: {len(pins)} kit pins, all the same commit")


def version_now():
    """As the kit's workflow does (its `meta` job)."""
    base = json.loads((REPO / TAURI_DIR / "tauri.conf.json").read_text()).get("version", "")
    if not re.fullmatch(r"\d+\.\d+\.\d+", base):
        raise Failed(f"{TAURI_DIR}/tauri.conf.json's version is {base!r}, not x.y.z")
    env = {**os.environ, "TZ": "UTC"}
    log = ["git", "log", "-1", "--format=%cd"]
    stamp = run([*log, "--date=format-local:%Y%m%d%H%M%S"], REPO, env=env).strip()
    pub_date = run([*log, "--date=format-local:%Y-%m-%dT%H:%M:%SZ"], REPO, env=env).strip()
    return base, f"{base}-main.{stamp}", pub_date


def copy_tracked(to: Path):
    for name in run(["git", "ls-files", "-z"], REPO).split("\0"):
        src = REPO / name
        if name and src.is_file() and not src.is_symlink():
            dst = to / name
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(src, dst)


def stamp(kit: Path, base: str, version: str, work: Path):
    copy = work / "repo"
    copy_tracked(copy)
    before = (REPO / "Cargo.lock").read_bytes()
    print(run([sys.executable, str(kit / "release/stamp-version.py"), version, TAURI_DIR, str(copy)], REPO).rstrip())

    conf = json.loads((copy / TAURI_DIR / "tauri.conf.json").read_text())
    if conf.get("version") != version:
        raise Failed(f"the copy's tauri.conf.json says {conf.get('version')!r}, not {version}")
    if f'version = "{version}"' not in (copy / "Cargo.toml").read_text():
        raise Failed("the workspace's version wasn't stamped")
    # Nothing else in tauri.conf.json moved: the updater's rules are what was committed.
    committed = json.loads((REPO / TAURI_DIR / "tauri.conf.json").read_text())
    if {**conf, "version": base} != committed:
        raise Failed("the stamp changed more than the version in tauri.conf.json")

    # `--locked` fails if the stamped manifests and the stamped lock disagree.
    meta = json.loads(run(["cargo", "metadata", "--locked", "--format-version", "1"], copy))
    members = set(meta["workspace_members"])
    ours = [p for p in meta["packages"] if p["id"] in members]
    stale = sorted(p["name"] for p in ours if p["version"] != version)
    if stale or not any(p["name"] == "sy-app" for p in ours):
        raise Failed(f"after the stamp these crates aren't at {version}: {stale or 'sy-app is missing'}")
    if (REPO / "Cargo.lock").read_bytes() != before:
        raise Failed("the dry run changed this checkout's Cargo.lock")
    print(f"stamp: {version} in tauri.conf.json and {len(ours)} crates; the lock agrees")

    # A second stamp is refused, so a job can't stamp twice.
    again = subprocess.run(
        [sys.executable, str(kit / "release/stamp-version.py"), version, TAURI_DIR, str(copy)],
        cwd=REPO, text=True, capture_output=True,
    )
    if again.returncode == 0:
        raise Failed("a second stamp was accepted")


def minisign_check(pub_file: Path, bundle: Path, sig_file: Path, version: str):
    """Checks a `tauri signer sign` signature against a public key, as minisign does."""
    from cryptography.exceptions import InvalidSignature
    from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey

    def text(path):
        return base64.b64decode(path.read_text().strip(), validate=True).decode()

    pub = base64.b64decode(text(pub_file).splitlines()[1])
    lines = text(sig_file).splitlines()
    sig = base64.b64decode(lines[1])
    comment = lines[2].removeprefix("trusted comment: ")
    over_all = base64.b64decode(lines[3])
    if pub[:2] != b"Ed" or sig[2:10] != pub[2:10]:
        raise Failed("the signature names another key")
    data = bundle.read_bytes()
    if sig[:2] == b"ED":
        data = hashlib.blake2b(data, digest_size=64).digest()
    elif sig[:2] != b"Ed":
        raise Failed("the signature isn't Ed25519")
    key = Ed25519PublicKey.from_public_bytes(pub[10:])
    try:
        key.verify(sig[10:], data)
        key.verify(over_all, sig[10:] + comment.encode())
    except InvalidSignature:
        raise Failed(f"{sig_file.name} doesn't check against the key that made it") from None
    if f"version:{version}" not in comment.split("\t"):
        raise Failed(f"{sig_file.name} isn't bound to {version}")


def manifest(kit: Path, tauri: str, version: str, pub_date: str, work: Path):
    cli = shlex.split(tauri)
    app_dir = REPO / "app"
    key = work / "throwaway.key"
    run([*cli, "signer", "generate", "--ci", "-p", "", "-w", str(key)], app_dir)
    dist = work / "dist"
    dist.mkdir()
    # The installer's name starts with the app's, which lives in the brand file (D37).
    name = json.loads((REPO / "brand/brand.json").read_text())["name"]
    bundle = dist / f"{name}_{version}_x64-setup.exe"
    bundle.write_bytes(b"a stand-in for the installer: the dry run builds nothing\n")
    run([*cli, "signer", "sign", "-f", str(key), "-p", "", "--app-version", version, str(bundle)], app_dir)
    sig = bundle.with_name(bundle.name + ".sig")
    minisign_check(key.with_name(key.name + ".pub"), bundle, sig, version)
    # A changed file is refused: the check above is a real one.
    changed = dist / "changed.exe"
    changed.write_bytes(bundle.read_bytes() + b"x")
    try:
        minisign_check(key.with_name(key.name + ".pub"), changed, sig, version)
    except Failed:
        pass
    else:
        raise Failed("a changed file passed the signature check")
    changed.unlink()
    key.unlink()

    writer = [sys.executable, str(kit / "release/write-manifest.py"), "--app", APP, "--version", version,
              "--pub-date", pub_date, "--notes", "A dry run.", "--bundle", f"windows={bundle}"]  # fmt: skip
    out = dist / "latest.json"
    run([*writer, "--out", str(out)], REPO)
    made = json.loads(out.read_text())
    url = f"https://github.com/snds/releases/releases/download/{APP}-main/{bundle.name}"
    entry = made["platforms"].get("windows-x86_64", {})
    if made["version"] != version or entry.get("url") != url or entry.get("signature") != sig.read_text().strip():
        raise Failed(f"latest.json isn't what the app reads: {made}")
    # The same version again would take the channel nowhere: refused.
    again = subprocess.run([*writer, "--previous", str(out), "--out", str(dist / "again.json")],
                           cwd=REPO, text=True, capture_output=True)  # fmt: skip
    if again.returncode == 0 or "isn't newer" not in again.stderr:
        raise Failed(f"publishing {version} over itself wasn't refused: {again.stderr}")
    print(f"manifest: latest.json for {APP}-main names {bundle.name}, signed for {version}")
    print("          (a throwaway key, checked; the same version twice is refused)")


def main(argv):
    p = argparse.ArgumentParser(description="Dry-run the release path: no build, nothing published")
    p.add_argument("kit", type=Path, help="a checkout of snds/app-updates at the pinned commit")
    p.add_argument("--tauri", help="the app's Tauri CLI, run from app/; adds the signed stand-in manifest")
    a = p.parse_args(argv)
    kit = a.kit.resolve()
    try:
        check_kit(kit)
        workflow_pins()
        tests = subprocess.run([sys.executable, str(kit / "release/test_release.py")], cwd=kit, text=True, capture_output=True)
        if tests.returncode != 0:
            raise Failed(f"the kit's script tests failed:\n{tests.stdout}{tests.stderr}")
        print(f"kit tests: {tests.stderr.strip().splitlines()[-3]}; {tests.stderr.strip().splitlines()[-1]}")
        base, version, pub_date = version_now()
        print(f"version: a push of this commit would be {version}")
        with tempfile.TemporaryDirectory(prefix="sy-release-dry-run-") as work:
            stamp(kit, base, version, Path(work))
            if a.tauri:
                manifest(kit, a.tauri, version, pub_date, Path(work))
            else:
                print("manifest: skipped (no --tauri)")
    except Failed as e:
        print(f"release dry run: {e}", file=sys.stderr)
        return 1
    print("release dry run: passed. Nothing was built, signed with a real key, or published.")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
