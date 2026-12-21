#!/usr/bin/env python3
"""Wrap the access process in a signed app bundle with its provisioning profile (Stage 4 item 6).

Usage: python3 scripts/bundle-access.py [--binary <sy-access>] [--out <folder>]
       python3 scripts/bundle-access.py --self-test

Why a bundle: the data protection keychain and a Secure Enclave key kept in it need entitlements
that only a provisioning profile grants, and only an app bundle carries a profile (SP3, SP3b).
On a bare program both fail with -34018.

- The binary defaults to target/release/sy-access; the bundle is written to
  target/release/bundle/access/<Name> Access.app (the name from brand/brand.json).
- The bundle id is design.snds.sy.access, the launch agent's label too.
- The profile is the newest unexpired one in Xcode's folders whose application identifier is
  <team>.design.snds.sy.access. On the free Personal Team, Xcode makes it: see
  docs/stage-4/secure-storage-mac.md for the one-time steps. Profiles from the free team last
  days, so a rebuild in Xcode renews it.
- Entitlements are only the two the profile grants and the vault needs:
  com.apple.application-identifier and com.apple.developer.team-identifier. The keychain items
  then live in the access process's own default group, the application identifier, which no
  other program can see (SP3b).
- Signed by scripts/sign-mac.py's identity, hardened runtime on. Run it outside the Bash sandbox,
  on a Mac with the Apple Development certificate.
"""
from __future__ import annotations

import datetime
import importlib.util
import json
import plistlib
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
BUNDLE_ID = "design.snds.sy.access"
PROFILE_DIRS = [
    Path.home() / "Library" / "Developer" / "Xcode" / "UserData" / "Provisioning Profiles",
    Path.home() / "Library" / "MobileDevice" / "Provisioning Profiles",
]


def app_name() -> str:
    return json.loads((REPO / "brand" / "brand.json").read_text())["name"] + " Access"


def version() -> str:
    conf = json.loads((REPO / "app" / "src-tauri" / "tauri.conf.json").read_text())
    return conf.get("version", "0.0.0")


def info_plist(name: str, ver: str) -> dict:
    return {
        "CFBundleIdentifier": BUNDLE_ID,
        "CFBundleName": name,
        "CFBundleExecutable": "sy-access",
        "CFBundlePackageType": "APPL",
        "CFBundleShortVersionString": ver,
        "CFBundleVersion": ver,
        "CFBundleInfoDictionaryVersion": "6.0",
        "LSMinimumSystemVersion": "13.0",
        # A background process: no Dock icon, no menu bar.
        "LSUIElement": True,
    }


def profile_fits(profile: dict, now: datetime.datetime) -> bool:
    """A profile for this bundle id, not expired."""
    ent = profile.get("Entitlements", {})
    teams = profile.get("TeamIdentifier") or []
    if not teams:
        return False
    if ent.get("com.apple.application-identifier") != f"{teams[0]}.{BUNDLE_ID}":
        return False
    exp = profile.get("ExpirationDate")
    if not isinstance(exp, datetime.datetime):
        return False
    if exp.tzinfo is None:
        exp = exp.replace(tzinfo=datetime.timezone.utc)
    return exp > now


def entitlements(profile: dict) -> dict:
    """Only what the vault needs, copied from what the profile grants."""
    ent = profile["Entitlements"]
    out = {"com.apple.application-identifier": ent["com.apple.application-identifier"]}
    if "com.apple.developer.team-identifier" in ent:
        out["com.apple.developer.team-identifier"] = ent["com.apple.developer.team-identifier"]
    return out


def decode(path: Path) -> dict | None:
    r = subprocess.run(["security", "cms", "-D", "-i", str(path)], capture_output=True)
    if r.returncode:
        return None
    try:
        return plistlib.loads(r.stdout)
    except Exception:
        return None


def find_profile(now: datetime.datetime) -> tuple[Path, dict] | None:
    best = None
    for d in PROFILE_DIRS:
        for p in sorted(d.glob("*.provisionprofile")) if d.is_dir() else []:
            prof = decode(p)
            if prof and profile_fits(prof, now):
                if best is None or prof["ExpirationDate"] > best[1]["ExpirationDate"]:
                    best = (p, prof)
    return best


def lay_out(out: Path, binary: Path, profile: Path, name: str, ver: str) -> Path:
    """The bundle's folders and files, before signing. Replaces an older bundle there."""
    app = out / f"{name}.app"
    if app.exists():
        shutil.rmtree(app)
    (app / "Contents" / "MacOS").mkdir(parents=True)
    shutil.copy2(binary, app / "Contents" / "MacOS" / "sy-access")
    shutil.copyfile(profile, app / "Contents" / "embedded.provisionprofile")
    with (app / "Contents" / "Info.plist").open("wb") as f:
        plistlib.dump(info_plist(name, ver), f)
    return app


def sign_mac():
    spec = importlib.util.spec_from_file_location("sign_mac", REPO / "scripts" / "sign-mac.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    def opt(flag, default):
        return Path(argv[argv.index(flag) + 1]).resolve() if flag in argv else default
    binary = opt("--binary", REPO / "target" / "release" / "sy-access")
    out = opt("--out", REPO / "target" / "release" / "bundle" / "access")
    if sys.platform != "darwin":
        print("bundle-access: the signed bundle is made on a Mac only", file=sys.stderr)
        return 2
    if not binary.is_file():
        print(f"bundle-access: {binary} isn't there; build it first (cargo build --release -p sy-access)",
              file=sys.stderr)
        return 2
    try:
        app, path, prof, ident = make_bundle(binary, out, app_name(), version())
    except BundleError as e:
        print(f"bundle-access: {e}", file=sys.stderr)
        return e.code
    exp = prof["ExpirationDate"]
    print(f"made {app}, signed with {ident.split(':')[0]}; its profile ({path.name}) lasts until "
          f"{exp:%Y-%m-%d}")
    return 0


class BundleError(Exception):
    """Why no bundle was made, with the exit code main gives it."""

    def __init__(self, message: str, code: int = 2):
        super().__init__(message)
        self.code = code


def make_bundle(binary: Path, out: Path, name: str, ver: str) -> tuple[Path, Path, dict, str]:
    """Lay out, sign and verify the bundle. Returns the app, its profile's path and contents, and the
    signing identity's name. scripts/renew-access.py makes its bundle through this too."""
    found = find_profile(datetime.datetime.now(datetime.timezone.utc))
    if not found:
        raise BundleError(f"no unexpired provisioning profile for {BUNDLE_ID}. Make one in Xcode "
                          "(docs/stage-4/secure-storage-mac.md, step 1), then run this again.")
    path, prof = found
    app = lay_out(out, binary, path, name, ver)
    sm = sign_mac()
    sha, ident = sm.pick()
    with tempfile.NamedTemporaryFile("wb", suffix=".plist", delete=False) as f:
        plistlib.dump(entitlements(prof), f)
        ent_path = Path(f.name)
    try:
        sm.sign(app, sha, ident.startswith("Developer ID Application:"), ent_path)
    finally:
        ent_path.unlink(missing_ok=True)
    r = subprocess.run(["codesign", "--verify", "--strict", str(app)], capture_output=True, text=True)
    if r.returncode:
        raise BundleError(f"the bundle doesn't verify: {r.stderr.strip()}", 1)
    return app, path, prof, ident


def self_test() -> int:
    """What runs off the Mac: the profile choice, the entitlements, the layout."""
    fails = 0

    def ok(name, cond):
        nonlocal fails
        print(("ok  " if cond else "FAIL ") + name)
        fails += 0 if cond else 1

    now = datetime.datetime(2026, 11, 8, tzinfo=datetime.timezone.utc)
    later = datetime.datetime(2026, 11, 15)
    good = {"TeamIdentifier": ["TEAM1"], "ExpirationDate": later,
            "Entitlements": {"com.apple.application-identifier": f"TEAM1.{BUNDLE_ID}",
                             "com.apple.developer.team-identifier": "TEAM1",
                             "get-task-allow": True,
                             "keychain-access-groups": ["TEAM1.*"]}}
    ok("a profile for this bundle id fits", profile_fits(good, now))
    ok("an expired one doesn't", not profile_fits({**good, "ExpirationDate": datetime.datetime(2026, 11, 1)}, now))
    other = {**good, "Entitlements": {"com.apple.application-identifier": "TEAM1.design.snds.SP3b"}}
    ok("another app's profile doesn't", not profile_fits(other, now))
    ok("a wildcard profile doesn't", not profile_fits(
        {**good, "Entitlements": {"com.apple.application-identifier": "TEAM1.*"}}, now))
    ok("no team, no fit", not profile_fits({**good, "TeamIdentifier": []}, now))
    e = entitlements(good)
    ok("only the two entitlements are signed in", set(e) == {
        "com.apple.application-identifier", "com.apple.developer.team-identifier"})
    ok("no debugging entitlement and no wildcard group", "get-task-allow" not in e and "keychain-access-groups" not in e)
    with tempfile.TemporaryDirectory() as t:
        t = Path(t)
        (t / "sy-access").write_bytes(b"binary")
        (t / "p.provisionprofile").write_bytes(b"profile")
        app = lay_out(t / "out", t / "sy-access", t / "p.provisionprofile", "Demo Access", "1.2.3")
        info = plistlib.loads((app / "Contents" / "Info.plist").read_bytes())
        ok("the bundle has its binary, profile and Info.plist",
           (app / "Contents" / "MacOS" / "sy-access").read_bytes() == b"binary"
           and (app / "Contents" / "embedded.provisionprofile").read_bytes() == b"profile"
           and info["CFBundleIdentifier"] == BUNDLE_ID and info["CFBundleExecutable"] == "sy-access"
           and info["LSUIElement"] is True and info["CFBundleShortVersionString"] == "1.2.3")
        again = lay_out(t / "out", t / "sy-access", t / "p.provisionprofile", "Demo Access", "1.2.4")
        ok("laying out again replaces the old bundle",
           plistlib.loads((again / "Contents" / "Info.plist").read_bytes())["CFBundleVersion"] == "1.2.4")
    print("all passed" if not fails else f"{fails} failed")
    return 1 if fails else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
