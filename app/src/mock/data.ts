import type { IconName } from "@unicron/ui";
// Sample data. Personal projects only; scan findings are stated generically. The app shows it
// where the engine has nothing to say yet (batons, jobs), and in a plain browser, where there's
// no engine at all. Each place it appears is marked "Sample".

import type { Issue } from "@/generated/Issue";
import type { Overview } from "@/generated/Overview";
import type { Severity } from "@/generated/Severity";

export type { Severity };
export type Health = "ok" | "warning" | "critical";

export type Project = {
  id: string;
  name: string;
  health: Health;
  focus: string;
  next: string;
  decisions: string[];
  blocked?: string;
  updated: string;
  agent: string;
};

/** An agent's proposed fix, shown as a diff with Accept and Reject (D84). */
export type Proposal = { file: string; lines: { kind: "context" | "remove" | "add"; text: string }[] };

export const lastSession = {
  date: "2026-10-15",
  who: "Claude Opus 5.5 · Claude Code · Work MBP",
  summary: "Stage 1 planned. Fix-backs applied and merged. The front end was decided: Fontface's stack with an Emphasis Engine theme.",
  next: "Stage 1, item 1: scaffold the Cargo workspace with macOS and Windows CI.",
};

export const needsYou: { icon: IconName; text: string; detail: string }[] = [
  { icon: "badge", text: "Apple Developer membership", detail: "Waiting on Apple support. Blocks the passkey and Touch ID spikes." },
  { icon: "desktop_windows", text: "Time on the Windows PC", detail: "3D graph, Windows Hello, PRF and the surface probe." },
  { icon: "key", text: "Your YubiKey's firmware version", detail: "5.2 or later works; 5.8 or later gives one-touch setup." },
];

export const projects: Project[] = [
  {
    id: "synapse", name: "Synapse", health: "ok",
    focus: "Stage 1: core engine and CLI.",
    next: "Scaffold the Cargo workspace with macOS and Windows CI.",
    decisions: ["Order of Stage 1 and Stage 2"],
    blocked: "Three spikes wait on the Windows PC or the Apple Developer membership.",
    updated: "2026-10-15", agent: "Claude Opus 5.5 · Claude Code",
  },
  {
    id: "fontface", name: "Fontface", health: "ok",
    focus: "Phase 1 polish after the first user test.",
    next: "Your on-screen check: title bar, settings, tags, sync between two Macs, previews.",
    decisions: [], updated: "2026-10-14", agent: "Claude Opus 5.5 · Claude Code",
  },
  {
    id: "mailbird", name: "Mailbird", health: "warning",
    focus: "Phase 24 in review.",
    next: "Review the open pull request. Rename before release (the name is taken).",
    decisions: ["The new name"], updated: "2026-10-15", agent: "Claude Opus 5.5 · Claude Code",
  },
  {
    id: "emphasis", name: "Emphasis Engine", health: "ok",
    focus: "First real consumer: this app's theme.",
    next: "Wire its button state tokens into the shared components.",
    decisions: [], updated: "2026-10-15", agent: "Claude Opus 5.5 · Claude Code",
  },
  {
    id: "shadegraph", name: "ShadeGraph", health: "ok",
    focus: "Phase 1.",
    next: "React Flow shell, starter nodes, inspector, JSON save and load.",
    decisions: [], updated: "2026-09-20", agent: "Claude · Claude Code",
  },
  {
    id: "lcars", name: "LCARS Generative Interface", health: "warning",
    focus: "Residuals on the reference scene.",
    next: "Measure the four uncued residuals, then build to them.",
    decisions: [], blocked: "Baton is three weeks old.", updated: "2026-09-24", agent: "Claude · Cursor",
  },
];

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
