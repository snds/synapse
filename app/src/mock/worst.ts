// Worst-case sample content (Sean's review, F3): what each sheet and list must survive, so the
// layouts are judged against the content that breaks them, not the content that flatters them.
// Browser only (the app shows the real workspace). Switched on from the command palette.
//
// The cases, by sheet:
// - Issue: a summary of 600 characters; a check id of 80 with no spaces; paths of 200 characters
//   with no spaces; 5,000 files; a fix of several paragraphs; a diff with a 300-character line.
// - Fix: 300 files; a 400-line diff.
// - Skill: the longest name the spec allows (64); a description at the limit (1,024); 40
//   triggers, some long; 25 prerequisites, related skills and lenses; 800 documents linking here.
// - Node: a 150-character label; 600 links out and 900 in.
// - Agent app: 30 places it reads, with long paths, a third over their size limit.
// - Project: a 120-character title; every baton field several paragraphs; 400 timeline entries
//   with a 3,000-character session; 25 connections; 50 open tickets with long titles and labels;
//   40 projects in four personas.
// - Profile: a 60-character name and a 50-character device name.

const KEY = "sample-worst";

export function worstCase(): boolean {
  try {
    return localStorage.getItem(KEY) === "on";
  } catch {
    return false;
  }
}

export function setWorstCase(on: boolean): void {
  try {
    if (on) localStorage.setItem(KEY, "on");
    else localStorage.removeItem(KEY);
  } catch {
    // Not kept; the switch only lasts for this page.
  }
}

const words = "the workspace keeps every rule skill and decision in plain files so agents and people read the same thing and nothing drifts".split(" ");
/** Ordinary prose of about `n` characters. */
function prose(n: number, seed = 0): string {
  let out = "";
  for (let i = seed; out.length < n; i++) out += (out ? " " : "") + words[i % words.length];
  return out.slice(0, n).replace(/\s\S*$/, "") + ".";
}
/** A path with no spaces of about `n` characters. */
function longPath(n: number, i = 0): string {
  let p = `07-projects/${i}-a-project-with-a-very-long-folder-name`;
  while (p.length < n) p += `/nested-folder-${p.length}-without-any-spaces`;
  return p.slice(0, n - 3) + ".md";
}
const range = (n: number) => Array.from({ length: n }, (_, i) => i);
const day = (i: number) => new Date(Date.parse("2026-10-17T12:00:00Z") - i * 36 * 3_600_000).toISOString();

const LONG_TITLE = "A project whose name goes on far longer than any sensible name should, to see where the title wraps and what it pushes";

function worstProjects() {
  const personas = ["personal", "work", "a-client-with-a-long-name", "volunteer"];
  return range(40).map((i) => ({
    path: i === 0 ? `07-projects/99-${"x".repeat(60)}/SESSION-STATE.md` : `07-projects/${i}-project/SESSION-STATE.md`,
    title: i === 0 ? LONG_TITLE : `Project ${i}: ${prose(20 + (i % 5) * 12, i)}`,
    modified: Math.floor(Date.parse(day(i)) / 1000),
    profile: `${personas[i % 4]}-solo`,
    persona: personas[i % 4],
    fields: {
      current_focus: prose(i === 0 ? 900 : 120, i),
      next_action: prose(i === 0 ? 700 : 90, i + 3),
      last_action: prose(i === 0 ? 1500 : 80, i + 5),
      open_decisions: i % 3 ? "None" : prose(400, i + 7),
      blocked_on: i % 4 ? "nothing" : prose(250, i + 9),
      working_set: longPath(220, i),
    },
  }));
}

function worstPast(path: string) {
  return {
    moments: range(400).map((i) => {
      const kind = i % 3 === 0 ? "commit" : i % 3 === 1 ? "session" : "history";
      return {
        date: kind === "commit" ? day(i) : day(i).slice(0, 10),
        title: i === 1 ? prose(300, i) : prose(40 + (i % 7) * 10, i),
        body: kind === "commit" ? "" : kind === "session" ? `Agent: ${prose(80)}\nProject(s): 99\nSummary: ${prose(i === 1 ? 3000 : 400, i)}` : prose(500, i),
        agent: kind === "commit" ? "A person with a long display name" : kind === "session" ? `${prose(40)} · Claude Code (cloud session) · a-machine-with-a-long-hostname.local` : null,
        kind,
        source: kind === "session" ? "06-context/session-log-archive.md" : i % 5 === 0 ? `${path.replace("SESSION-STATE.md", "")}history/2025-${String((i % 12) + 1).padStart(2, "0")}.md` : path,
        commit: kind === "commit" ? `${i}`.padStart(40, "a") : null,
        tier: kind === "commit" ? "record" : kind === "session" || i % 5 === 0 ? "long-term" : "recent",
      };
    }),
    notes: range(6).map((i) => ({ source: i % 2 ? "06-context/project-context-detail.md" : "06-context/project-context.md", section: i % 2 ? LONG_TITLE : "Active Projects", text: prose(1200, i) })),
  };
}

function worstOverview(base: unknown) {
  const b = base as Record<string, unknown>;
  return {
    ...b,
    issues: [
      {
        check: "walls.persona-content-with-a-check-identifier-that-has-no-spaces-at-all-anywhere",
        severity: "critical",
        category: "wall-leak",
        nodes: range(5).map((i) => longPath(200, i)),
        count: 5000,
        summary: prose(600),
        fix: `${prose(400)}\n\n${prose(300, 4)}`,
        fix_kind: "edit",
        proposal: {
          file: longPath(200),
          lines: [
            { kind: "context", text: prose(80) },
            { kind: "remove", text: `value: ${"x".repeat(300)}` },
            { kind: "add", text: `value: "${"y".repeat(300)}"` },
            ...range(40).map((i) => ({ kind: "context" as const, text: prose(60, i) })),
          ],
        },
      },
      ...((b.issues as unknown[]) ?? []),
    ],
  };
}

function worstSkills(base: unknown[]) {
  return [
    {
      path: "03-skills/a-skill-with-the-longest-name-the-agent-skills-spec-allows-xx/SKILL.md",
      name: "a-skill-with-the-longest-name-the-agent-skills-spec-allows-xx",
      description: prose(1024),
      tier: "spoke",
      hub: "lead-ui-designer",
      domain: "a-domain-with-a-long-name",
      triggers: 40,
    },
    ...base,
  ];
}

function worstSkillFile() {
  const list = (n: number, w: string) => range(n).map((i) => `${w}-${i}-with-a-longer-name`);
  const fm = {
    name: "a-skill-with-the-longest-name-the-agent-skills-spec-allows-xx",
    description: prose(1024),
    triggers: [...range(30).map((i) => `trigger ${i}`), ...range(10).map((i) => prose(70, i))],
    prerequisites: list(25, "prerequisite"),
    related: list(25, "related"),
    governed_by: list(25, "lens"),
    surfaces: ["claude-code", "cursor", "codex", "windsurf", "claude-desktop"],
  };
  const text = `---\nname: ${fm.name}\n---\n\n# ${LONG_TITLE}\n\n${range(60).map((i) => prose(300, i)).join("\n\n")}\n`;
  return {
    file: { path: "03-skills/x/SKILL.md", text, ending: "\n", bom: false, hash: "worst" },
    readonly: null,
    node: { type: "skill", id: "s-worst", title: LONG_TITLE, class: "typed", frontmatter: fm, fm_error: null },
    issues: range(12).map((i) => ({ check: `check.${i}`, severity: (["critical", "high", "medium", "low", "info"] as const)[i % 5], category: "x", nodes: [longPath(120)], count: 1, summary: prose(200, i), fix: prose(100, i), fix_kind: "edit" })),
    form: null,
  };
}

function worstApps() {
  return range(3).map((a) => ({
    id: `app-${a}`,
    label: a === 0 ? `An agent app with a very long product name, version ${"9.".repeat(10)}0` : `App ${a}`,
    detected: a !== 2,
    detect: range(8).map((i) => ({ kind: i % 2 ? "command" : "bundle", value: longPath(120, i), found: i % 3 === 0 ? null : i % 2 === 0, version: i === 0 ? "1.2.3-beta.4+build.5678" : null, hosts: [] })),
    locations: range(30).map((i) => ({
      level: i % 2 ? "user" : "project",
      path: `~/${longPath(160, i)}`,
      accepts: ["rules", "skills", "tools", "settings"].slice(0, (i % 4) + 1),
      exists: i % 4 !== 0,
      dir: i % 2 === 0,
      bytes: i % 2 ? 9_999_999 + i : null,
      entries: i % 2 ? null : 12_000 + i,
      over_limit: i % 3 === 0,
    })),
  }));
}

function worstTickets() {
  return range(50).map((i) => ({
    kind: i % 3 ? "issue" : "pull",
    number: 10_000 + i,
    title: i === 0 ? prose(400) : prose(60 + (i % 5) * 20, i),
    url: `https://github.com/an-organization-with-a-long-name/a-repository-with-a-long-name/issues/${10_000 + i}`,
    updated: day(i),
    labels: range(i % 6).map((j) => `label-${j}-${"long".repeat(j)}`),
  }));
}

function worstConnections() {
  return range(25).map((i) => {
    const kind = ["github", "jira", "linear", "checkout", "bitbucket"][i % 5];
    return {
      kind,
      label: kind === "jira" ? `PROJECTWITHALONGKEY-${100_000 + i}` : `an-organization-with-a-long-name/repository-${i}-${"x".repeat(30)}`,
      url: kind === "checkout" && i % 2 ? null : `https://example.com/${longPath(150, i)}`,
      repo: kind === "github" ? `an-organization-with-a-long-name/repository-${i}` : null,
      path: kind === "checkout" ? `/Users/someone/Projects/${longPath(120, i)}` : null,
    };
  });
}

/** The worst-case answer for a method, or undefined to use the ordinary sample. */
export function worstApi(method: string, params: Record<string, unknown>, sample: (m: string, p: unknown) => unknown): unknown {
  switch (method) {
    case "overview":
      return worstOverview(sample(method, params));
    case "projects":
      return worstProjects();
    case "project_timeline":
      return worstPast(String(params.path));
    case "project_connections":
      return worstConnections();
    case "project_tickets":
      return worstTickets();
    case "skills":
      return worstSkills(sample(method, params) as unknown[]);
    case "file":
      return String(params.path).includes("longest-name") ? worstSkillFile() : undefined;
    case "backlinks":
      return range(800).map((i) => ({ source: longPath(100, i), kind: "link", origin: "body" }));
    case "agent_apps":
      return worstApps();
    case "profile":
      return { name: "A Person With A Very Long Full Name That Keeps On Going", user: "a-very-long-login-name", device: "A Very Long Device Name For A Mac With Many Words", system: "macos" };
    case "proposals": {
      const base = sample(method, params) as Record<string, unknown>[];
      return [{ ...base[0], id: "999-worst", title: prose(240), why: prose(400), files: range(300).map((i) => longPath(150, i)) }, ...base];
    }
    case "proposal":
      return params.id === "999-worst"
        ? { ...(sample(method, params) as object), id: "999-worst", title: prose(240), why: prose(400), files: range(300).map((i) => longPath(150, i)), diff: `--- a/${longPath(150)}\n+++ b/${longPath(150)}\n@@ -1,400 +1,400 @@\n${range(400).map((i) => `${i % 3 === 0 ? "-" : i % 3 === 1 ? "+" : " "}${prose(i % 10 === 0 ? 300 : 80, i)}`).join("\n")}` }
        : undefined;
    default:
      return undefined;
  }
}
