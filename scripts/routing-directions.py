#!/usr/bin/env python3
"""The routing suite on directions (Stage L item L3.5), end to end through the command line.

On a copy of each workspace, in both frontmatter dialects (the ten T2 workspaces are wsx's; a
small layered workspace written here is the registry's, with load chains and skill files of a real
length):

1. X9: `sy routing test --json` has no failure in the directions families, before and after
   summaries and route files are written (`sy summaries propose`, `sy directions propose`, each
   applied with `sy apply`, as a person would).
2. X10: one `directions` call reaches every skill's file in fewer tokens than today's route files:
   on every T2 workspace, and on the layered one once its summaries are fresh (without them its
   map is smaller than the hashes a direction carries, which the suite reports as a warning). The
   table shows each with and without summaries.
3. X8: after one skill file moves, `sy directions check` and `sy routing test` both fail at once,
   with no regeneration in between.

Usage: python3 scripts/routing-directions.py <sy-binary>
"""
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
FAMILIES = ["directions", "directions-request", "route-files", "tokens"]


def sy(binary, *args):
    return subprocess.run([binary, *args], capture_output=True, text=True)


def suite(binary, ws):
    r = sy(binary, "routing", "test", str(ws), "--json")
    # A failing run (exit 1) prints its report on stderr.
    try:
        return json.loads(r.stdout if r.returncode == 0 else r.stderr)
    except json.JSONDecodeError:
        raise SystemExit(f"sy routing test {ws} exited {r.returncode}: {r.stdout}{r.stderr}")


def directions_failures(report):
    return [f for f in report["findings"] if f["family"] in FAMILIES and f["severity"] == "fail"]


def apply(binary, ws, db, *propose):
    r = sy(binary, *propose, str(ws), "--db", str(db), "--json")
    if r.returncode != 0:
        raise SystemExit(f"sy {' '.join(propose)}: {r.stdout}{r.stderr}")
    saved = json.loads(r.stdout)
    if saved is None:
        return
    a = sy(binary, "apply", str(ws), saved["id"], "--db", str(db))
    if a.returncode != 0:
        raise SystemExit(f"sy apply {saved['id']}: {a.stdout}{a.stderr}")


LONG = "Read every part of this before you start, and keep it in mind. " * 80
SKILLS = {
    "base": ("foundation", ["basics"], "The basics every skill builds on."),
    "design": ("hub", ["design work"], "Design foundations: type, space, color."),
    "color": ("spoke", ["dark-mode palette", "contrast ratio"], "Color for interfaces."),
    "type": ("spoke", ["type scale"], "Type scales and pairing."),
}
CHAINS = {"design": ["base", "design"], "color": ["base", "design", "color"], "type": ["base", "design", "type"]}


def layered(ws):
    """Sean's dialect, small: a registry with load chains, frontmatter, a tool and a project."""
    def put(rel, text):
        p = ws / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text)
    put("AGENTS.md", "# Rules\n\nEvery write is a proposal.\n")
    put("03-skills/skills.registry.json", json.dumps({
        "skills": {n: {"tier": t, "triggers": trig} for n, (t, trig, _) in SKILLS.items()},
        "load_chains": CHAINS}))
    for n, (_, _, desc) in SKILLS.items():
        put(f"03-skills/{n}/SKILL.md", f"---\nname: {n}\ndescription: {desc}\n---\n# {n}\n\n{desc}\n\n{LONG}\n")
    put("09-tools/lint.py", "print('lint')\n")
    put("06-context/CRITICAL_FACTS.md", "# Facts\n")
    put("07-projects/01-app/SESSION-STATE.md", "# Baton\n\n## Live handoff\n\n- Next action: ship it.\n")
    put("07-projects/01-app/README.md", "# App\n\nThe app.\n")


def row(name, when, rep):
    t = rep["directions"]["tokens"]
    s = t["by_skill"]
    return (f"{name:<24} {rep['dialect']:<8} {when:<16} {t['skills']:>4} {t['with_summaries']:>4} "
            f"{s['today']:>8} {s['floor']:>8} {s['call']:>8} {s['route_file']:>9} {t['saving'] * 100:>6.1f}%")


def main():
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    binary = str(Path(sys.argv[1]).resolve())
    sources = sorted(p for p in (REPO / "corpus" / "t2").iterdir() if (p / "AGENTS.md").is_file())
    sources.append(None)  # the layered workspace, written below
    problems = []
    lines = [f"{'workspace':<24} {'dialect':<8} {'summaries':<16} {'skls':>4} {'L1':>4} "
             f"{'today':>8} {'floor':>8} {'call':>8} {'routefile':>9} {'saved':>7}"]
    dialects = set()
    with tempfile.TemporaryDirectory() as tmp:
        for src in sources:
            name = src.name if src else "layered"
            ws = Path(tmp) / name
            if src:
                shutil.copytree(src, ws)
            else:
                layered(ws)
            db = Path(tmp) / f"{name}.db"
            for when in ("none", "fresh"):
                if when == "fresh":
                    apply(binary, ws, db, "summaries", "propose")
                    apply(binary, ws, db, "directions", "propose")
                rep = suite(binary, ws)
                dialects.add(rep["dialect"])
                lines.append(row(name, when, rep))
                for f in directions_failures(rep):
                    problems.append(f"{name} ({when}): {f['family']}: {f.get('skill') or ''} {f['message']}")
                s = rep["directions"]["tokens"]["by_skill"]
                # Without summaries, a map as small as the layered one costs less than the hashes
                # a direction carries: the suite warns. Everywhere else it must hold.
                if (rep["dialect"] == "wsx" or when == "fresh") and not s["call"] < s["today"]:
                    problems.append(f"{name} ({when}): X10: directions {s['call']} tokens, today {s['today']}")
                if when == "fresh" and rep["directions"]["route_files"]["files"] == 0:
                    problems.append(f"{name}: no route file was written")
            # X8: move one skill's file; both checks fail at the next parse.
            skill = next(p for p in sorted((ws / "03-skills").glob("*/SKILL.md")))
            skill.rename(skill.with_name("SKILL.moved"))
            check = sy(binary, "directions", "check", str(ws))
            if check.returncode != 1:
                problems.append(f"{name}: X8: sy directions check exited {check.returncode} after a move")
            rep = suite(binary, ws)
            if not any(f["family"] == "route-files" and f["severity"] == "fail" for f in rep["findings"]):
                problems.append(f"{name}: X8: the routing suite didn't fail on a moved file")
    print("\n".join(lines))
    if dialects != {"wsx", "registry"}:
        problems.append(f"expected both dialects, saw {sorted(dialects)}")
    if problems:
        print("\nFAIL")
        print("\n".join(problems))
        return 1
    print(f"\nPASS: X9, X10 and X8 on {len(sources)} workspaces in both dialects")
    return 0


if __name__ == "__main__":
    sys.exit(main())
