// Sample data. Personal projects only; scan findings are stated generically. The app shows it
// where the engine has nothing to say yet (batons, jobs), and in a plain browser, where there's
// no engine at all. Each place it appears is marked "Sample".

import type { IndexIssue } from "@/generated/IndexIssue";
import type { Overview } from "@/generated/Overview";

export type Severity = "critical" | "high" | "medium" | "low" | "info";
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

export const needsYou = [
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
export const sampleOverview: Overview & { issues: (IndexIssue & { proposal?: Proposal })[] } = {
  workspace: "~/Projects/workspace",
  report: { seen: 1900, parsed: 0, unchanged: 1900, removed: 0, moved: [], millis: 195 },
  coverage: {
    files: 1900, typed: 1899, excluded: 1, unknown: 0,
    markdown_with_frontmatter: 1003, frontmatter_invalid: 1, edges: 2005, links: 4493, nested_repos: 1,
  },
  issues: [
    {
      severity: "critical", check: "walls.persona-content", path: "08-knowledge",
      title: "Employer specifics in personal files",
      detail: "56 files: hostnames, file keys and product plans sit in skills, knowledge and batons in a public repo.",
      fix: "Deferred until after Stage 3 (D65). Sealed facts move them into the encrypted persona store.",
    },
    {
      severity: "high", check: "reach.routed", path: "03-skills",
      title: "Skills with no triggers",
      detail: "56 of 78 engineering, data and product skills have no triggers. Several keep their phrases in description prose, which the router doesn't read.",
      fix: "Move the phrases into metadata.triggers.",
    },
    {
      severity: "high", check: "facts.drift", path: "08-knowledge/design",
      title: "Two contrast rules with no winner",
      detail: "One color entry says APCA first; another says WCAG first. Nothing says which one wins.",
      fix: "Record one decision, and mark the other entry as refuted by it.",
    },
    {
      severity: "medium", check: "frontmatter.portable", path: "07-projects/18-bootstrap-generator/SPEC.md",
      title: "Version values that YAML reads as numbers",
      detail: "An unquoted 1.10 reads as the number 1.1 in every YAML reader.",
      fix: "Quote the value.",
      proposal: { file: "07-projects/18-bootstrap-generator/SPEC.md", lines: [
        { kind: "context", text: "title: wsx bootstrap generator" },
        { kind: "remove", text: "version: 0.2" },
        { kind: "add", text: "version: \"0.2\"" },
        { kind: "context", text: "status: active" },
      ] },
    },
    {
      severity: "medium", check: "coverage.should-move", path: "07-projects/03-example",
      title: "A separate project inside the workspace",
      detail: "This folder has its own git repository, so it's skipped by the index (D86).",
      fix: "Move it to the Projects folder (D62).",
    },
    {
      severity: "low", check: "skills.description-length", path: "03-skills",
      title: "Descriptions over 1,024 characters",
      detail: "52 skills. The Agent Skills spec caps descriptions at 1,024 characters.",
      fix: "Shorten them, moving routing detail into metadata.triggers (D53).",
    },
  ],
};

export const recentJobs = [
  { icon: "radar", name: "Deep scan", detail: "730 files · 639 findings · 35 min", when: "Oct 14" },
  { icon: "fact_check", name: "Standards check", detail: "29 standards · 3 research agents", when: "Oct 14" },
  { icon: "alt_route", name: "Routing oracle", detail: "5,488 requests · 119/119 cases", when: "Oct 14" },
];
