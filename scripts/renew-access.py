#!/usr/bin/env python3
"""Renew the installed access bundle (<name> Access.app)'s provisioning profile before it runs out.

Usage: python3 scripts/renew-access.py --xcode-project <path/to/Access.xcodeproj> [--days 3]
                                        [--dry-run] [--notify]
       python3 scripts/renew-access.py timer on --xcode-project <path> | timer off | timer status
       python3 scripts/renew-access.py --self-test

Why: the free Personal Team's profiles last about a week. The access process that is running keeps
working after its profile ends, but the next start (a restart, an update, a reboot) fails, and with
it every sign-in the vault keeps (docs/stage-4/secure-storage-mac.md, step 1.5). This does by
itself what that step asks you to do by hand.

What one run does, and stops at the first step that fails, leaving the installed bundle as it was:

1. Reads the installed bundle's embedded profile. With more than --days days left (default 3), it
   says so and stops. Nothing else runs.
2. Builds the Xcode project with `xcodebuild -allowProvisioningUpdates`, which renews the profile
   with no prompt while Xcode is signed in to your Apple account. It stops if no profile newer than
   the installed one appears.
3. Makes a new bundle from the INSTALLED program's own bytes, never from the repo's build: it
   copies the installed `sy-access`, removes its signature, and signs it again with the new profile
   (bundle-access.py's make_bundle). It then checks that the new program, with its signature removed
   again, is byte for byte the installed one with its signature removed. So only the signature and
   the profile change, never the code.
4. --dry-run stops here and says what it would do. A dry run with no newer profile goes on with
   the current one, so the re-signing and the byte check can be tried at any time.
5. Carries the admin entry forward, as the review recipe does: the installed `sy-access` runs
   `register admin <installed> --next <new>` ([D202](../docs/plan/decisions.md#d202)). This is the
   one step that edits helpers.json. It never registers a program: with no admin entry for that
   path it changes nothing, and the swap goes ahead (nothing was accepted there to keep).
6. Swaps the new bundle in, restarts the access process from it (`autostart on`), and checks that
   `status` names the keychain. If the new bundle won't start, it puts the old one back.

--notify posts a macOS notification when a run fails, so a failure is not silent. The timer passes
it. A run with nothing to do is quiet.

`timer on` writes ~/Library/LaunchAgents/design.snds.sy.access-renew.plist: a check every hour
and one at login. Xcode may keep a profile until it has run out, so a run that gets no newer one
while the old one still lasts is quiet and tries again next hour. The running access process keeps
working past the end; the run at login covers a restart after it. Its log is
~/Library/Logs/design.snds.sy.access-renew.log. `timer off` removes it.

Run it outside any agent's sandbox: codesign needs the keychain.
"""
from __future__ import annotations

import datetime
import importlib.util
import os
import plistlib
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
LABEL = "design.snds.sy.access-renew"
DEFAULT_DAYS = 3
START_SECONDS = 15
CARRIED = "is accepted there too"
NOT_REGISTERED = "isn't registered as"


class Stop(Exception):
    """A step failed; the message says what and what to do."""


def bundle_access():
    spec = importlib.util.spec_from_file_location("bundle_access", REPO / "scripts" / "bundle-access.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def installed_app(ba) -> Path:
    return Path.home() / "Applications" / f"{ba.app_name()}.app"


def program(app: Path) -> Path:
    return app / "Contents" / "MacOS" / "sy-access"


def expiry(prof: dict) -> datetime.datetime:
    exp = prof["ExpirationDate"]
    return exp if exp.tzinfo else exp.replace(tzinfo=datetime.timezone.utc)


def days_left(prof: dict, now: datetime.datetime) -> float:
    return (expiry(prof) - now).total_seconds() / 86400


def needs_renewal(prof: dict | None, now: datetime.datetime, days: float) -> bool:
    """No readable profile counts as needing one: a bundle without one can't start either."""
    return prof is None or days_left(prof, now) <= days


def scheme_for(project: Path) -> str:
    """Xcode's new-project template names the scheme after the project."""
    return project.stem


def xcodebuild_args(project: Path, derived: Path) -> list[str]:
    return ["xcodebuild", "-project", str(project), "-scheme", scheme_for(project),
            "-configuration", "Debug", "-destination", "platform=macOS",
            "-derivedDataPath", str(derived), "-allowProvisioningUpdates", "build"]


def carried_forward(said: str) -> str:
    """What `register admin … --next …` answered: carried, nothing to carry, or failed."""
    if CARRIED in said:
        return "carried"
    if NOT_REGISTERED in said:
        return "none"
    return "failed"


def run(cmd: list[str], **kw) -> subprocess.CompletedProcess:
    return subprocess.run(cmd, capture_output=True, text=True, **kw)


def unsigned_copy(binary: Path, dest: Path) -> Path:
    shutil.copy2(binary, dest)
    r = run(["codesign", "--remove-signature", str(dest)])
    if r.returncode:
        raise Stop(f"couldn't remove the signature from a copy of {binary}: {r.stderr.strip()}")
    return dest


def renew(project: Path | None, days: float, dry_run: bool) -> str:
    ba = bundle_access()
    now = datetime.datetime.now(datetime.timezone.utc)
    app = installed_app(ba)
    if not program(app).is_file():
        raise Stop(f"no {app.stem} at {app}; install it first (docs/stage-4/secure-storage-mac.md, step 3)")
    old = ba.decode(app / "Contents" / "embedded.provisionprofile")
    if not needs_renewal(old, now, days):
        return f"the profile lasts until {expiry(old):%Y-%m-%d %H:%M} UTC; nothing to do"

    # 2. Xcode renews the profile.
    if project is None or not project.is_dir():
        raise Stop("the Xcode project isn't there; pass --xcode-project (secure-storage-mac.md, step 1)")
    with tempfile.TemporaryDirectory(prefix="sy-access-renew-") as t:
        t = Path(t)
        r = run(xcodebuild_args(project, t / "derived"))
        if r.returncode:
            tail = "\n".join((r.stdout + r.stderr).strip().splitlines()[-5:])
            raise Stop(f"Xcode couldn't build {project.name} (is Xcode signed in to your Apple account?):\n{tail}")
        found = ba.find_profile(now)
        newer = found is not None and (old is None or expiry(found[1]) > expiry(old))
        if not newer:
            if old is not None and expiry(old) > now and not dry_run:
                # Xcode may keep a profile until it has run out; the next run tries again.
                return (f"Xcode kept the profile that lasts until {expiry(old):%Y-%m-%d %H:%M} UTC; "
                        "trying again next run")
            if not (dry_run and found):
                raise Stop("Xcode built, but no newer profile appeared. Open the project in Xcode, "
                           "check Signing & Capabilities, and build once by hand.")

        # 3. The installed program's bytes, signed again with the new profile.
        info = plistlib.loads((app / "Contents" / "Info.plist").read_bytes())
        before = unsigned_copy(program(app), t / "sy-access")
        try:
            new_app, _, prof, ident = ba.make_bundle(before, t / "out", app.stem,
                                                     info.get("CFBundleShortVersionString", ba.version()))
        except ba.BundleError as e:
            raise Stop(str(e)) from e
        after = unsigned_copy(program(new_app), t / "after")
        if before.read_bytes() != after.read_bytes():
            raise Stop("the new bundle's program isn't the installed one with a new signature; "
                       "nothing was changed")
        until = f"{expiry(prof):%Y-%m-%d %H:%M} UTC"
        if dry_run:
            return (f"dry run: would carry the admin entry forward and swap in a bundle signed with "
                    f"{ident.split(':')[0]}, its profile lasting until {until}")

        # 5. Carry the admin entry forward (D202), with the installed program.
        r = run([str(program(app)), "register", "admin", str(program(app)), "--next", str(program(new_app))])
        said = (r.stdout + r.stderr).strip()
        if carried_forward(said) == "failed":
            raise Stop(f"carrying the admin entry forward failed, so nothing was swapped: {said}")

        # 6. Swap, restart, check; put the old bundle back if the new one won't start.
        staged = app.with_name(app.name + f".new-{os.getpid()}")
        kept = app.with_name(app.name + f".old-{os.getpid()}")
        shutil.rmtree(staged, ignore_errors=True)
        if run(["ditto", str(new_app), str(staged)]).returncode:
            shutil.rmtree(staged, ignore_errors=True)
            raise Stop(f"couldn't copy the new bundle next to {app}")
        app.rename(kept)
        staged.rename(app)
        if started(app):
            shutil.rmtree(kept, ignore_errors=True)
            return f"renewed: the profile now lasts until {until}, and the access process restarted from it"
        shutil.rmtree(app, ignore_errors=True)
        kept.rename(app)
        started(app)
        raise Stop("the renewed bundle didn't start, so the old one is back in place and running")


def started(app: Path) -> bool:
    """Restart the access process from app, then check it opened the keychain."""
    if run([str(program(app)), "autostart", "on"]).returncode:
        return False
    # launchd returns before the program listens, and macOS checks a newly signed one first.
    for _ in range(START_SECONDS):
        s = run([str(program(app)), "status"])
        if s.returncode == 0:
            return "keychain" in s.stdout
        time.sleep(1)
    return False


def notify(text: str) -> None:
    # The text goes in as an argument, never into the script itself.
    # The title is the brand's name, from brand/brand.json, never written here.
    run(["osascript", "-e", "on run argv", "-e",
         "display notification (item 1 of argv) with title (item 2 of argv)", "-e", "end run",
         text, bundle_access().app_name()])


def timer_plist(project: Path, log: Path) -> dict:
    return {
        "Label": LABEL,
        "ProgramArguments": ["/usr/bin/python3", str(REPO / "scripts" / "renew-access.py"),
                             "--xcode-project", str(project), "--notify"],
        # Hourly: the check is one file read, and Xcode is only called in the last days.
        "StartInterval": 3600,
        "RunAtLoad": True,
        "StandardOutPath": str(log),
        "StandardErrorPath": str(log),
    }


def timer(what: str, project: Path | None) -> int:
    home = Path.home()
    plist = home / "Library" / "LaunchAgents" / f"{LABEL}.plist"
    domain = f"gui/{os.getuid()}"
    if what == "status":
        print(f"on: {plist}" if plist.exists() else "off")
        return 0
    run(["launchctl", "bootout", f"{domain}/{LABEL}"])
    if what == "off":
        plist.unlink(missing_ok=True)
        print("off: the renewal check is removed")
        return 0
    if what != "on":
        print("renew-access: timer on|off|status", file=sys.stderr)
        return 2
    if project is None or not project.is_dir():
        print("renew-access: timer on needs --xcode-project <path to the .xcodeproj>", file=sys.stderr)
        return 2
    log = home / "Library" / "Logs" / f"{LABEL}.log"
    plist.parent.mkdir(parents=True, exist_ok=True)
    with plist.open("wb") as f:
        plistlib.dump(timer_plist(project.resolve(), log), f)
    r = run(["launchctl", "bootstrap", domain, str(plist)])
    if r.returncode:
        print(f"renew-access: launchctl couldn't load {plist}: {r.stderr.strip()}", file=sys.stderr)
        return 1
    print(f"on: checks hourly and at login; log {log}")
    return 0


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    project = Path(argv[argv.index("--xcode-project") + 1]).expanduser() if "--xcode-project" in argv else None
    if argv[:1] == ["timer"]:
        return timer(argv[1] if len(argv) > 1 else "status", project)
    if sys.platform != "darwin":
        print("renew-access: runs on a Mac only", file=sys.stderr)
        return 2
    days = float(argv[argv.index("--days") + 1]) if "--days" in argv else DEFAULT_DAYS
    stamp = f"{datetime.datetime.now():%Y-%m-%d %H:%M}"
    try:
        print(f"{stamp} {renew(project, days, '--dry-run' in argv)}")
        return 0
    except Stop as e:
        print(f"{stamp} renew-access: {e}", file=sys.stderr)
        if "--notify" in argv:
            notify("Couldn't renew its profile, so sign-ins stop at the next restart. "
                   "Open the Access project in Xcode and build it once.")
        return 1


def self_test() -> int:
    """What runs off the Mac: when to renew, the Xcode call, the carry-forward answers, the timer."""
    fails = 0

    def ok(name, cond):
        nonlocal fails
        print(("ok  " if cond else "FAIL ") + name)
        fails += 0 if cond else 1

    now = datetime.datetime(2026, 12, 21, 12, tzinfo=datetime.timezone.utc)
    prof = lambda d: {"ExpirationDate": (now + datetime.timedelta(days=d)).replace(tzinfo=None)}
    ok("a week left: nothing to do", not needs_renewal(prof(7), now, 3))
    ok("three days left: renew", needs_renewal(prof(3), now, 3))
    ok("already run out: renew", needs_renewal(prof(-1), now, 3))
    ok("no readable profile: renew", needs_renewal(None, now, 3))
    ok("a naive date is read as UTC", abs(days_left(prof(2), now) - 2) < 1e-9)
    args = xcodebuild_args(Path("/x/Access.xcodeproj"), Path("/t/d"))
    ok("Xcode may renew the profile, for this project's scheme",
       "-allowProvisioningUpdates" in args and args[args.index("-scheme") + 1] == "Access"
       and args[-1] == "build")
    ok("a carried entry", carried_forward("…: the new build from /n is accepted there too, SHA-256 ab") == "carried")
    ok("no admin entry: nothing to carry",
       carried_forward("/p isn't registered as admin, so nothing was carried forward.") == "none")
    ok("anything else is a failure", carried_forward("refused: not an admin") == "failed")
    p = timer_plist(Path("/x/Access.xcodeproj"), Path("/l.log"))
    ok("the timer runs hourly and at login, and notifies on failure",
       p["Label"] == LABEL and p["RunAtLoad"] is True and p["StartInterval"] == 3600
       and p["ProgramArguments"][-1] == "--notify" and "/x/Access.xcodeproj" in p["ProgramArguments"])
    global run
    real_run, real_sleep, answers = run, time.sleep, []

    def fake(cmd, **kw):
        code, said = (0, "") if cmd[1] == "autostart" else answers.pop(0) if len(answers) > 1 else answers[0]
        return subprocess.CompletedProcess(cmd, code, said, "")

    run, time.sleep = fake, lambda s: None
    try:
        answers[:] = [(1, ""), (1, ""), (0, "the data protection keychain")]
        ok("a slow start is waited for", started(Path("/x/A.app")))
        answers[:] = [(1, "")]
        ok("a program that never answers didn't start", not started(Path("/x/A.app")))
        answers[:] = [(0, "memory only")]
        ok("one that can't open the keychain didn't start", not started(Path("/x/A.app")))
    finally:
        run, time.sleep = real_run, real_sleep
    print("all passed" if not fails else f"{fails} failed")
    return 1 if fails else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
