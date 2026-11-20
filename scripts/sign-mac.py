#!/usr/bin/env python3
"""Sign the Mac app bundle with an Apple identity on this Mac: the helper apps first, then the app.
A helper's other programs (the CLI beside the service) are signed before the helper that holds them.

Usage: python3 scripts/sign-mac.py [<path to the .app>] [--entitlements <plist>]
       python3 scripts/sign-mac.py --self-test

- The bundle defaults to target/release/bundle/macos/<Name>.app, the name from brand/brand.json.
- The identity is SY_SIGN_IDENTITY when set (a name or a SHA-1), otherwise the one Apple
  Development or Developer ID Application identity in the keychain. With more than one, it stops
  and asks for SY_SIGN_IDENTITY. Nothing personal is kept in the repo: no team, no name.
- Hardened runtime on. Developer ID signatures get a secure timestamp; development ones don't.
- Run it outside the Bash sandbox: inside, the keychain's trust service can't be reached and no
  identity is valid.

After `npm run tauri build -- --bundles app`. Tauri signs the app binary alone, ad hoc, and its
signature doesn't seal the bundle, so the helper and the app are signed here, inside out.
"""
import json
import os
import plistlib
import re
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent


def identities():
    out = subprocess.run(["security", "find-identity", "-v", "-p", "codesigning"],
                         capture_output=True, text=True).stdout
    found = re.findall(r'\)\s+([0-9A-F]{40})\s+"([^"]+)"', out)
    return [(sha, name) for sha, name in found
            if name.startswith(("Apple Development:", "Developer ID Application:"))]


def pick():
    wanted = os.environ.get("SY_SIGN_IDENTITY")
    found = identities()
    if wanted:
        for sha, name in found:
            if wanted in (sha, name):
                return sha, name
        sys.exit(f"sign-mac: SY_SIGN_IDENTITY ({wanted}) isn't a valid signing identity here")
    if not found:
        sys.exit("sign-mac: no Apple Development or Developer ID Application identity in the keychain "
                 "(outside the Bash sandbox?)")
    if len(found) > 1:
        sys.exit("sign-mac: more than one identity; set SY_SIGN_IDENTITY to one of:\n  "
                 + "\n  ".join(f"{sha} {name}" for sha, name in found))
    return found[0]


def sign(path, sha, developer_id, entitlements=None):
    cmd = ["codesign", "--force", "--options", "runtime", "--sign", sha,
           "--timestamp" if developer_id else "--timestamp=none"]
    if entitlements:
        cmd += ["--entitlements", str(entitlements)]
    r = subprocess.run(cmd + [str(path)], capture_output=True, text=True)
    if r.returncode:
        sys.exit(f"sign-mac: {path.name}: {r.stderr.strip()}")


def other_programs(bundle):
    """The programs in a bundle's Contents/MacOS besides its own executable (`sy` beside the
    service). codesign seals them as nested code, so each must be signed before the bundle is."""
    info = bundle / "Contents" / "Info.plist"
    main = plistlib.loads(info.read_bytes()).get("CFBundleExecutable") if info.is_file() else None
    return sorted(p for p in (bundle / "Contents" / "MacOS").iterdir()
                  if p.is_file() and not p.is_symlink() and p.name != main and os.access(p, os.X_OK))


def self_test():
    import tempfile
    with tempfile.TemporaryDirectory() as t:
        app = Path(t) / "Demo Service.app"
        macos = app / "Contents" / "MacOS"
        macos.mkdir(parents=True)
        (app / "Contents" / "Info.plist").write_bytes(plistlib.dumps({"CFBundleExecutable": "sy-service"}))
        for name, mode in (("sy-service", 0o755), ("sy", 0o755), ("notes.txt", 0o644)):
            (macos / name).write_text("x")
            (macos / name).chmod(mode)
        found = [p.name for p in other_programs(app)]
        assert found == ["sy"], found
        (macos / "sy").unlink()
        assert other_programs(app) == []
    print("sign-mac self-test: ok")


def main():
    args = sys.argv[1:]
    if args == ["--self-test"]:
        return self_test()
    entitlements = None
    if "--entitlements" in args:
        i = args.index("--entitlements")
        entitlements = Path(args[i + 1]).resolve()
        del args[i:i + 2]
    if args:
        app = Path(args[0]).resolve()
    else:
        name = json.loads((REPO / "brand" / "brand.json").read_text())["name"]
        app = REPO / "target" / "release" / "bundle" / "macos" / f"{name}.app"
    if not app.is_dir():
        sys.exit(f"sign-mac: {app} isn't there; build it first (npm run tauri build -- --bundles app)")
    sha, name = pick()
    developer_id = name.startswith("Developer ID Application:")
    helpers = sorted((app / "Contents" / "Library" / "LoginItems").glob("*.app"))
    tools = 0
    for helper in helpers:
        for tool in other_programs(helper):
            sign(tool, sha, developer_id)
            tools += 1
        sign(helper, sha, developer_id)
    sign(app, sha, developer_id, entitlements)
    r = subprocess.run(["codesign", "--verify", "--deep", "--strict", str(app)], capture_output=True, text=True)
    if r.returncode:
        sys.exit(f"sign-mac: the signed bundle doesn't verify: {r.stderr.strip()}")
    info = subprocess.run(["codesign", "-dv", str(app)], capture_output=True, text=True).stderr
    team = re.search(r"TeamIdentifier=(\S+)", info)
    print(f"signed {app.name}, {len(helpers)} helper(s) and {tools} program(s) beside them with {name.split(':')[0]}, "
          f"team {team[1] if team else '?'}; the bundle verifies")


if __name__ == "__main__":
    main()
