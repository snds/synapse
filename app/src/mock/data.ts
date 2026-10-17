import type { IconName } from "@unicron/ui";
// Sample data. Personal projects only; scan findings are stated generically. The app shows it
// where the engine has nothing to say yet (batons, jobs), and in a plain browser, where there's
// no engine at all. Each place it appears is marked "Sample".

import type { Issue } from "@/generated/Issue";
import type { Project as GenProject } from "@/generated/Project";
import type { Skill as GenSkill } from "@/generated/Skill";
import type { SavedProposal } from "@/lib/engine";
import type { Overview } from "@/generated/Overview";
import type { Severity } from "@/generated/Severity";

export type { Severity };
export type Health = "ok" | "warning" | "critical";

/** An agent's proposed fix, shown as a diff with Accept and Reject (D84). */
export type Proposal = { file: string; lines: { kind: "context" | "remove" | "add"; text: string }[] };

const day = (iso: string) => Math.floor(Date.parse(iso) / 1000);

/** Batons (D57), as the service's `projects` method returns them. */
export const sampleProjects: GenProject[] = [
  {
    path: "07-projects/26-app/SESSION-STATE.md", title: "This app", modified: day("2026-10-16T18:00:00-07:00"),
    fields: {
      current_focus: "Stage 2: app and tray.",
      next_action: "Build the screens on the service's API.",
      last_action: "The service, its local API, conformance and the lock.",
      open_decisions: "None",
      blocked_on: "Signing: an Apple team, and a Windows signing route.",
    },
  },
  {
    path: "07-projects/27-fonts/SESSION-STATE.md", title: "Font manager", modified: day("2026-10-14T12:00:00-07:00"),
    fields: { current_focus: "Phase 1 polish after the first user test.", next_action: "Your on-screen check of the title bar and settings.", open_decisions: "None", blocked_on: "nothing" },
  },
  {
    path: "07-projects/28-mail/SESSION-STATE.md", title: "Mail client", modified: day("2026-10-15T09:00:00-07:00"),
    fields: { current_focus: "Phase 24 in review.", next_action: "Review the open pull request.", open_decisions: "The new name", blocked_on: "nothing" },
  },
  {
    path: "07-projects/12-graph/SESSION-STATE.md", title: "Node graph editor", modified: day("2026-09-20T09:00:00-07:00"),
    fields: { current_focus: "Phase 1.", next_action: "The shell, starter nodes and an inspector.", blocked_on: "nothing" },
  },
];

/** Skills, as the service's `skills` method returns them. */
export const sampleSkills: GenSkill[] = [
  { path: "03-skills/design-foundations/SKILL.md", name: "design-foundations", description: "The foundation every design skill builds on.", tier: "foundation", hub: null, domain: "design", triggers: 12 },
  { path: "03-skills/found-color/SKILL.md", name: "found-color", description: "Color science for interfaces.", tier: "foundation", hub: null, domain: "design", triggers: 9 },
  { path: "03-skills/lead-ui-designer/SKILL.md", name: "lead-ui-designer", description: "The UI design hub.", tier: "hub", hub: null, domain: "design", triggers: 20 },
  { path: "03-skills/uid-color-for-ui/SKILL.md", name: "uid-color-for-ui", description: "Color for interfaces: palettes, roles, contrast.", tier: "spoke", hub: "lead-ui-designer", domain: "design", triggers: 8 },
  { path: "03-skills/eng-foundations/SKILL.md", name: "eng-foundations", description: "The engineering foundation.", tier: "foundation", hub: null, domain: "engineering", triggers: 10 },
  { path: "03-skills/qa/SKILL.md", name: "qa", description: "The quality lens that runs after work.", tier: "cross-cutting", hub: null, domain: null, triggers: 6 },
];

const sampleDiff = `--- a/07-projects/18-generator/SPEC.md
+++ b/07-projects/18-generator/SPEC.md
@@ -1,4 +1,4 @@
 ---
 title: Workspace generator
-version: 0.2
+version: "0.2"
 status: active
`;

/** Proposals waiting for review, as the service lists them. */
export const sampleProposals: SavedProposal[] = [
  {
    id: "001-fix-1-issue-in-1-file", title: "Fix 1 issue in 1 file", why: "conformance: a file changed and has a mechanical fix",
    created: "2026-10-16T17:58:00-07:00", state: "proposed", files: ["07-projects/18-generator/SPEC.md"], written: [],
  },
];

/** Answers the API's methods from the samples above, for a browser with no service behind it. */
export function sampleApi(method: string, params: unknown): unknown {
  const p = (params ?? {}) as Record<string, unknown>;
  switch (method) {
    case "overview":
      return sampleOverview;
    case "projects":
      return sampleProjects;
    case "skills":
      return sampleSkills;
    case "history":
      return Array.from({ length: 24 }, (_, i) => ({
        at: new Date(Date.parse("2026-10-16T18:00:00-07:00") - i * 3_600_000).toISOString(),
        critical: 1, high: 52 - Math.min(i, 3), medium: 1, low: 1, info: 6,
      }));
    case "proposals":
      return sampleProposals;
    case "proposal":
      return { ...sampleProposals[0], id: String(p.id), diff: sampleDiff };
    case "simulate": {
      const load = ["design-foundations", "found-color", "lead-ui-designer", "uid-color-for-ui"];
      const files = load.map((n, i) => ({ path: `03-skills/${n}/SKILL.md`, tokens: [3120, 2410, 2265, 1456][i] }));
      return {
        route: {
          load_set: { matched: ["uid-color-for-ui"], load, paths: files.map((f) => f.path), suggest: ["ds-advisor"], lenses: ["qa", "a11y-visual"] },
          hints: { lines: [], hits: [], unique: 0, any_layer0: false, followthrough: [] },
        },
        files,
        tokens: files.reduce((a, f) => a + f.tokens, 0),
        estimator: "bytes/4",
      };
    }
    case "settings":
      return {
        region: { locale: "en-US", time_zone: "America/Los_Angeles", source: "system" },
        region_setting: null,
        autostart: false,
        lock: { available: false, locked: false, method: null, idle_s: 900 },
      };
    case "set_region":
      return { locale: String(p.region ?? "en-US"), time_zone: "America/Los_Angeles", source: p.region ? "setting" : "system" };
    case "autostart":
      return Boolean(p.on);
    case "agent_apps":
      return [
        {
          id: "claude-code", label: "Claude Code", detected: true,
          detect: [{ kind: "command", value: "claude", found: true, version: null, hosts: [] }],
          locations: [
            { level: "user", path: "~/.claude/CLAUDE.md", accepts: ["rules"], exists: true, dir: false, bytes: 1740, entries: null, over_limit: false },
            { level: "user", path: "~/.claude/skills/", accepts: ["skills"], exists: true, dir: true, bytes: null, entries: 12, over_limit: false },
          ],
        },
        {
          id: "codex", label: "Codex", detected: false,
          detect: [{ kind: "command", value: "codex", found: false, version: null, hosts: [] }],
          locations: [{ level: "user", path: "~/.codex/AGENTS.md", accepts: ["rules"], exists: false, dir: false, bytes: null, entries: null, over_limit: false }],
        },
      ];
    case "apply":
    case "dismiss":
      return { ...sampleProposals[0], state: method === "apply" ? "applied" : "dismissed" };
    default:
      throw new Error(`${method} has no sample answer`);
  }
}

/** What the engine's `overview` command returns, for a browser with no engine behind it. */
export const sampleOverview: Overview & { issues: (Issue & { proposal?: Proposal })[] } = {
  workspace: "~/Projects/workspace",
  report: { seen: 1900, parsed: 0, unchanged: 1900, removed: 0, moved: [], millis: 195 },
  coverage: {
    files: 1900, typed: 1899, excluded: 1, unknown: 0,
    markdown_with_frontmatter: 1003, frontmatter_invalid: 1, edges: 2005, links: 4493, nested_repos: 1,
  },
  migrated: false,
  issues: [
    {
      check: "walls.persona-content", severity: "critical", category: "wall-leak",
      nodes: ["08-knowledge/example-a.md", "03-skills/example-b/SKILL.md"], count: 56,
      summary: "Employer specifics in personal files: hostnames, file keys and product plans in a public repo.",
      fix: "Deferred until after Stage 3 (D65). Sealed facts move them into the encrypted persona store.",
      fix_kind: "move",
    },
    {
      check: "skills.description-length", severity: "high", category: "description-length",
      nodes: ["03-skills/example-c/SKILL.md"], count: 1,
      summary: "The description is 1364 characters; the Agent Skills spec allows 1024.",
      fix: "Shorten it, moving routing detail into `metadata.triggers` (D53).", fix_kind: "edit",
    },
    {
      check: "frontmatter.portable", severity: "medium", category: "frontmatter",
      nodes: ["07-projects/18-bootstrap-generator/SPEC.md"], count: 1,
      summary: "An unquoted version: YAML reads 0.2 as a number.",
      fix: "Quote the value.", fix_kind: "mechanical",
      proposal: { file: "07-projects/18-bootstrap-generator/SPEC.md", lines: [
        { kind: "context", text: "title: wsx bootstrap generator" },
        { kind: "remove", text: "version: 0.2" },
        { kind: "add", text: "version: \"0.2\"" },
        { kind: "context", text: "status: active" },
      ] },
    },
    {
      check: "coverage.should-move", severity: "medium", category: "should-move",
      nodes: ["07-projects/03-example"], count: 1,
      summary: "A separate project inside the workspace: it has its own git repository, so it isn't indexed (D86).",
      fix: "Move it to the Projects folder (D62).", fix_kind: "move",
    },
    {
      check: "identity.present", severity: "info", category: "frontmatter",
      nodes: ["00-bootstrap/README.md", "01-frameworks/00-README.md"], count: 1016,
      summary: "Migration pending: 1016 nodes have no permanent ID yet.",
      fix: "The migration (model §13) adds a permanent ID to each node; the writer checks for collisions.",
      fix_kind: "mechanical",
    },
  ],
};

export const recentJobs: { icon: IconName; name: string; detail: string; when: string }[] = [
  { icon: "radar", name: "Deep scan", detail: "730 files · 639 findings · 35 min", when: "Oct 14" },
  { icon: "fact_check", name: "Standards check", detail: "29 standards · 3 research agents", when: "Oct 14" },
  { icon: "alt_route", name: "Routing oracle", detail: "5,488 requests · 119/119 cases", when: "Oct 14" },
];
