#!/usr/bin/env python3
"""S2, run for you: Obsidian open on the test vault while the app writes, every step scripted.

Usage: python3 scripts/s2-live.py <test vault> [--also <path> ...] [--keep]

What it needs, each checked first:
- Obsidian running with the test vault open, and its command-line tool on (Settings → General →
  Command line interface). The script types into Obsidian's own editor, saves through Obsidian's
  save command (so the Linter runs on save, as it does for you) and renames through Obsidian.
- The service running on the test vault (`scripts/s2-roundtrip.py point …`, then the app).
- The vault made by `s2-roundtrip.py make`, so the comparison at the end has its starting point.

What it does, in notes of its own under 08-knowledge/s2-auto/ (each starts with `draft: yes`,
which the service fixes by quoting):
1. Typing while a fix waits: words typed into the open note while the fix is applied. Passes when
   every word is on disk and in Obsidian, and the two agree.
2. Saving with a fix waiting: Obsidian's save (the Linter runs), then the fix. Passes when nothing
   in the note is lost and the fix is never written over a note that changed under it.
3. An edit in the app while the note is open in Obsidian. Passes when Obsidian shows it once.
4. Fighting: the fix applied, then changed back by hand twice within a minute. Passes when the
   service sets the note aside and drafts nothing more for it.
5. A rename in Obsidian. Passes when the note keeps its permanent ID.
Then the comparison: no file changed but these notes and any `--also` paths (S2's pass).

The notes stay in the vault (they're the intended edits); `--keep` leaves fixes waiting and the
set-aside note set aside, for a look in the app. Results go to <vault>.live.json beside it.
"""
import json
import os
import socket
import subprocess
import sys
import threading
import time
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
CLI = os.environ.get("OBSIDIAN_CLI", "/Applications/Obsidian.app/Contents/MacOS/obsidian-cli")
SOCKET = Path.home() / "Library/Application Support/design.snds.sy/run/service.sock"
FOLDER = "08-knowledge/s2-auto"


class Service:
    """One connection to the service's local API (D96): JSON-RPC, one message per line."""

    def __init__(self, subscribe=False):
        self.sock = socket.socket(socket.AF_UNIX)
        self.sock.settimeout(30)
        self.sock.connect(str(SOCKET))
        self.f = self.sock.makefile("rw")
        self.n = 0
        self.call("hello", {"api": 1})
        if subscribe:
            self.call("subscribe")

    def call(self, method, params=None):
        self.n += 1
        msg = {"jsonrpc": "2.0", "id": self.n, "method": method}
        if params is not None:
            msg["params"] = params
        self.f.write(json.dumps(msg) + "\n")
        self.f.flush()
        while True:
            line = self.f.readline()
            if not line:
                raise RuntimeError("the service closed the connection")
            r = json.loads(line)
            if r.get("id") == self.n:
                if "error" in r:
                    raise RuntimeError(r["error"].get("message", str(r["error"])))
                return r.get("result")


class Events:
    """The service's events, heard on a connection of their own."""

    def __init__(self):
        self.svc = Service(subscribe=True)
        self.svc.sock.settimeout(None)
        self.seen = []
        self.lock = threading.Lock()
        threading.Thread(target=self._read, daemon=True).start()

    def _read(self):
        for line in self.svc.f:
            try:
                m = json.loads(line)
            except ValueError:
                continue
            if m.get("method") == "event":
                with self.lock:
                    self.seen.append((time.time(), m["params"]["kind"], m["params"].get("data")))

    def since(self, t, kind, path):
        with self.lock:
            return [e for e in self.seen if e[0] >= t and e[1] == kind and about(e[2], path)]


def about(data, path):
    if not isinstance(data, dict):
        return False
    return data.get("path") == path or path in (data.get("files") or [])


def ob(vault, code, timeout=30):
    """Runs JavaScript in Obsidian, in this vault; returns its result as text."""
    r = subprocess.run(["perl", "-e", f"alarm {timeout}; exec @ARGV", CLI, f"vault={vault}", "eval", f"code={code}"],
                       stdin=subprocess.DEVNULL, capture_output=True, text=True)
    out = (r.stdout or "").strip()
    if out.startswith("=> "):
        return out[3:]
    raise RuntimeError(f"Obsidian didn't answer: {out or r.stderr.strip() or f'exit {r.returncode}'}")


LEAF = "const leafOf=p=>app.workspace.getLeavesOfType('markdown').find(l=>l.view.file?.path===p);"


def js(s):
    return json.dumps(s)


def open_note(vault, path):
    """Opens the note in a tab of its own, in Source mode: in Live Preview, Obsidian's Properties
    panel rewrites the frontmatter itself (a bare `yes` comes back quoted), so a hand edit to it
    only sticks in Source mode, as when you type it there."""
    ob(vault, LEAF + f"(async()=>{{const p={js(path)};let l=leafOf(p);if(!l){{l=app.workspace.getLeaf('tab');"
                     f"await l.openFile(app.vault.getAbstractFileByPath(p));}}const st=l.getViewState();"
                     f"if(!st.state?.source){{st.state={{...st.state,mode:'source',source:true}};await l.setViewState(st);}}"
                     f"app.workspace.setActiveLeaf(l,{{focus:true}});return 'ok'}})()")


def buffer(vault, path):
    return json.loads(ob(vault, LEAF + f"JSON.stringify(leafOf({js(path)})?.view.editor.getValue() ?? null)"))


def type_at_end(vault, path, text):
    ob(vault, LEAF + f"(()=>{{const e=leafOf({js(path)}).view.editor;e.replaceRange({js(text)},e.offsetToPos(e.getValue().length));return 'ok'}})()")


def replace_in(vault, path, old, new):
    """An edit as typing makes it: the first `old` in the open note becomes `new`."""
    return ob(vault, LEAF + f"(()=>{{const e=leafOf({js(path)}).view.editor;const s=e.getValue();const i=s.indexOf({js(old)});"
                            f"if(i<0)return 'missing';e.replaceRange({js(new)},e.offsetToPos(i),e.offsetToPos(i+{len(old)}));return 'ok'}})()")


def save_in_obsidian(vault, path):
    open_note(vault, path)
    ob(vault, "app.commands.executeCommandById('editor:save-file') ? 'ok' : 'no command'")


def disk(vault_dir, path):
    p = vault_dir / path
    return p.read_text() if p.exists() else None


def wait(pred, seconds, step=0.5):
    end = time.time() + seconds
    while time.time() < end:
        v = pred()
        if v:
            return v
        time.sleep(step)
    return None


def waiting_fix(svc, path):
    for p in svc.call("proposals") or []:
        if p.get("state") == "proposed" and path in (p.get("files") or []):
            return p
    return None


def apply_fix(svc, fix_id, tries=5):
    """Applies a fix the way the app does: a note changed in the last 3 s (the quiet period)
    is tried again shortly. Returns "applied" or why not."""
    for _ in range(tries):
        try:
            svc.call("apply", {"id": fix_id})
            return "applied"
        except RuntimeError as e:
            if "a moment ago" not in str(e):
                return f"refused ({e})"
            time.sleep(3.5)
    return "refused (still busy)"


def app_save(svc, path, change, tries=5):
    """Saves an edit through the app's editor path (`save`, compare and swap), the way the
    Library does: busy means try again shortly; moved means reopen and edit what's there now."""
    for _ in range(tries):
        opened = (svc.call("file", {"path": path}) or {}).get("file")
        if not opened:
            return "no file"
        r = svc.call("save", {"path": path, "base": opened["hash"], "base_text": opened["text"],
                              "text": change(opened["text"])})
        outcome = (r or {}).get("outcome")
        if outcome in ("written", "unchanged"):
            return outcome
        time.sleep(3.5)
    return f"not written ({outcome})"


def settle(vault, vault_dir, path, seconds=8):
    """Waits until Obsidian's open note and the file on disk agree, or the time is up."""
    return wait(lambda: buffer(vault, path) == disk(vault_dir, path), seconds)


def note(title, extra="", body=""):
    return f"---\ntitle: {title}\ndraft: yes\n{extra}---\n\n# {title}\n\n{body or 'A note the S2 run writes and reads.'}\n"


def main():
    args = sys.argv[1:]
    if not args or args[0].startswith("-"):
        sys.exit(__doc__)
    vault_dir = Path(args[0]).resolve()
    vault = vault_dir.name
    also = [args[i + 1] for i, a in enumerate(args) if a == "--also" and i + 1 < len(args)]
    keep = "--keep" in args
    results, made = [], []

    def record(name, ok, detail):
        results.append({"step": name, "pass": bool(ok), "detail": detail})
        print(f"{'pass' if ok else 'FAIL'}  {name}: {detail}", flush=True)

    # Preflight.
    if not (vault_dir.parent / f"{vault}.before.json").exists():
        sys.exit(f"s2-live: {vault_dir} has no starting point; make it with s2-roundtrip.py make")
    try:
        name = ob(vault, "app.vault.getName()")
    except RuntimeError as e:
        sys.exit(f"s2-live: Obsidian: {e}. Open the test vault in Obsidian, with Settings → General → Command line interface on.")
    if name != vault:
        sys.exit(f"s2-live: Obsidian answered from {name!r}, not {vault!r}")
    try:
        svc = Service()
    except OSError as e:
        sys.exit(f"s2-live: the service isn't running ({e}); point it at the test vault and open the app")
    workspace = (svc.call("overview") or {}).get("workspace")
    if Path(workspace or "").resolve() != vault_dir:
        sys.exit(f"s2-live: the service is on {workspace}, not the test vault; run s2-roundtrip.py point first")
    linter = json.loads(ob(vault, "JSON.stringify({on:!!app.plugins.plugins['obsidian-linter'],save:app.plugins.plugins['obsidian-linter']?.settings?.lintOnSave??null})"))
    print(f"Obsidian on {vault}; the service on it; the Linter {'on, linting on save' if linter['on'] and linter['save'] else 'not running: saves run without it'}.", flush=True)
    events = Events()
    stamp = time.strftime("%H%M%S")
    ob(vault, f"(async()=>{{if(!app.vault.getAbstractFileByPath({js(FOLDER)}))await app.vault.createFolder({js(FOLDER)});return 'ok'}})()")

    def create(stem, text):
        path = f"{FOLDER}/{stem}-{stamp}.md"
        ob(vault, f"(async()=>{{await app.vault.create({js(path)},{js(text)});return 'ok'}})()")
        made.append(path)
        return path

    # 1. Typing while a fix waits.
    a = create("typing", note("Typing while a fix waits"))
    open_note(vault, a)
    fix = wait(lambda: waiting_fix(svc, a), 15)
    if not fix:
        record("typing while a fix waits", False, "the service drafted no fix for draft: yes within 15 s")
    else:
        words, applied = [], {}

        def apply_now():
            try:
                svc2 = Service()
                applied["result"] = svc2.call("apply", {"id": fix["id"]})
            except RuntimeError as e:
                applied["error"] = str(e)

        t = None
        for i in range(12):
            w = f" typed{i}"
            words.append(w.strip())
            type_at_end(vault, a, w)
            if i == 4:
                t = threading.Thread(target=apply_now)
                t.start()
            time.sleep(0.4)
        t.join()
        settled = settle(vault, vault_dir, a, 10)
        text = disk(vault_dir, a) or ""
        lost = [w for w in words if w not in text]
        outcome = "applied while typing" if "result" in applied else f"refused while typing ({applied.get('error', '?')})"
        if "error" in applied:
            # Once typing has stopped and Obsidian has saved, a fix still waiting is tried again.
            time.sleep(4)
            again = waiting_fix(svc, a)
            if again:
                try:
                    svc.call("apply", {"id": again["id"]})
                    outcome += "; applied once typing stopped"
                except RuntimeError as e:
                    outcome += f"; still refused after typing stopped ({e})"
            settle(vault, vault_dir, a, 8)
            text = disk(vault_dir, a) or ""
            lost = [w for w in words if w not in text]
        fixed = 'draft: "yes"' in text
        ok = not lost and bool(settled)
        record("typing while a fix waits", ok,
               f"{len(words) - len(lost)}/{len(words)} typed words kept; Obsidian and the file "
               f"{'agree' if settled else 'disagree'}; the fix: {outcome}; {'quoted' if fixed else 'not applied'}")

    # 2. Saving with a fix waiting (the Linter runs on save).
    b = create("saving", note("Saving with a fix waiting", body="Text before the save."))
    open_note(vault, b)
    fix = wait(lambda: waiting_fix(svc, b), 15)
    if not fix:
        record("saving with a fix waiting", False, "the service drafted no fix within 15 s")
    else:
        before = disk(vault_dir, b)
        save_in_obsidian(vault, b)
        time.sleep(4)
        after_save = disk(vault_dir, b) or ""
        linted = after_save != before
        applied = apply_fix(svc, fix["id"])
        settled = settle(vault, vault_dir, b, 8)
        text = disk(vault_dir, b) or ""
        kept = "Text before the save." in text
        # The fix may be written only over the text it was drafted from: whatever the Linter
        # changed on save must still be there afterwards, but for the one line the fix quotes.
        lost_lint = [ln for ln in after_save.splitlines() if ln and ln != "draft: yes" and ln not in text.splitlines()]
        overwrote = linted and applied == "applied" and bool(lost_lint)
        ok = kept and bool(settled) and not overwrote
        record("saving with a fix waiting", ok,
               f"the Linter {'changed' if linted else 'left'} the note on save; the fix {applied}; "
               f"text {'kept' if kept else 'LOST'}; Obsidian and the file {'agree' if settled else 'disagree'}")

    # 3. An edit in the app while the note is open in Obsidian.
    c = create("app-edit", note("An edit in the app", body="Open in Obsidian."))
    open_note(vault, c)
    wait(lambda: (svc.call("file", {"path": c}) or {}).get("file"), 10)
    line = "Edited in the app."
    saved = app_save(svc, c, lambda t: t.rstrip("\n") + f"\n\n{line}\n")
    shown = wait(lambda: (buffer(vault, c) or "").count(line) == 1, 10)
    settled = settle(vault, vault_dir, c, 6)
    ok = saved == "written" and bool(shown) and bool(settled) and (disk(vault_dir, c) or "").count(line) == 1
    record("an edit in the app", ok,
           f"the app's save {saved}; Obsidian {'shows it once' if shown else 'does not show it once'}; "
           f"Obsidian and the file {'agree' if settled else 'disagree'}")

    # 4. Fighting: the fix changed back twice within a minute.
    d = create("fight", note("Fighting a fix"))
    open_note(vault, d)
    fix = wait(lambda: waiting_fix(svc, d), 15)
    if not fix:
        record("fighting a fix", False, "the service drafted no fix within 15 s")
    else:
        start = time.time()
        first = apply_fix(svc, fix["id"])
        if first != "applied":
            record("fighting a fix", False, f"the fix wasn't applied: {first}")
        else:
            wait(lambda: 'draft: "yes"' in (buffer(vault, d) or ""), 8)
            time.sleep(1)
            replace_in(vault, d, 'draft: "yes"', "draft: yes")  # back, once
            wait(lambda: "draft: yes\n" in (disk(vault_dir, d) or ""), 8)
            time.sleep(3)
            replace_in(vault, d, "draft: yes", 'draft: "yes"')  # fixed by hand
            wait(lambda: 'draft: "yes"' in (disk(vault_dir, d) or ""), 8)
            time.sleep(3)
            replace_in(vault, d, 'draft: "yes"', "draft: yes")  # back, twice
            contested = wait(lambda: events.since(start, "contested", d), 15)
            time.sleep(3)
            later = [p for p in (svc.call("proposals") or []) if d in (p.get("files") or []) and p.get("state") == "proposed"]
            within = time.time() - start < 60 + 15
            record("fighting a fix", bool(contested) and within,
                   f"{'set aside' if contested else 'NOT set aside'} after two changes back in "
                   f"{int(time.time() - start)} s; {len(later)} fix(es) still waiting for it")
            if not keep:
                svc.call("release", {"path": d})
                for p in later:
                    svc.call("dismiss", {"id": p["id"]})

    # 5. A rename in Obsidian keeps the permanent ID.
    ident = "n-s2" + time.strftime("%H%M%S").replace("0", "a").replace("1", "b")[:6]
    e = create("rename", f"---\nid: {ident}\ntitle: Renamed in Obsidian\n---\n\n# Renamed in Obsidian\n")
    known = wait(lambda: ((svc.call("file", {"path": e}) or {}).get("node") or {}).get("id"), 10)
    renamed = e.replace("rename-", "renamed-")
    ob(vault, f"(async()=>{{await app.fileManager.renameFile(app.vault.getAbstractFileByPath({js(e)}),{js(renamed)});return 'ok'}})()")
    made.remove(e)
    made.append(renamed)
    after = wait(lambda: ((svc.call("file", {"path": renamed}) or {}).get("node") or {}).get("id"), 10)
    gone = not ((svc.call("file", {"path": e}) or {}).get("node"))
    record("a rename keeps its ID", bool(known) and after == known and gone,
           f"before {known or 'no ID'}, after {after or 'no ID'}; the old path {'gone' if gone else 'still indexed'}")

    # Fixes the run left waiting for its own notes.
    if not keep:
        for p in svc.call("proposals") or []:
            if p.get("state") == "proposed" and any(f in made for f in p.get("files") or []):
                svc.call("dismiss", {"id": p["id"]})

    # The comparison: nothing changed but the intended notes.
    # Every note in the run's own folder is the run's (earlier runs' too), plus --also.
    own = [q.relative_to(vault_dir).as_posix() for q in (vault_dir / FOLDER).glob("*.md")]
    intended = sorted(set(made + own + also))
    cmp = subprocess.run([sys.executable, str(REPO / "scripts/s2-roundtrip.py"), "compare", str(vault_dir),
                          *sum((["--intended", p] for p in intended), [])], capture_output=True, text=True)
    print(cmp.stdout.strip(), flush=True)
    record("nothing else changed", cmp.returncode == 0, cmp.stdout.strip().splitlines()[-1] if cmp.stdout.strip() else cmp.stderr.strip())

    passed = all(r["pass"] for r in results)
    out = vault_dir.parent / f"{vault}.live.json"
    out.write_text(json.dumps({"run": time.strftime("%Y-%m-%dT%H:%M:%S%z"), "pass": passed, "linter": linter,
                               "notes": made, "steps": results}, indent=2) + "\n")
    print(f"S2 live: {'pass' if passed else 'FAIL'} — {sum(r['pass'] for r in results)} of {len(results)} steps. Saved {out}")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
