// Fixture data for the UI prototype. Personal projects only; scan findings are stated generically.
// Stage 1's engine replaces all of this with live data over Tauri commands (D81).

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

export type Issue = {
  id: string;
  severity: Severity;
  check: string;
  title: string;
  nodes: number;
  domain: string;
  detail: string;
  fix: string;
  diff?: { file: string; lines: { kind: "context" | "remove" | "add"; text: string }[] };
};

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

export const healthSummary = { critical: 8, high: 85, medium: 260, low: 287, info: 15, files: 730, lastRun: "Deep scan · 2026-10-14" };

export const issues: Issue[] = [
  {
    id: "i1", severity: "critical", check: "walls.persona-content", domain: "Workspace",
    title: "Employer specifics in personal files", nodes: 56,
    detail: "Hostnames, file keys and product plans sit in skills, knowledge and batons in a public repo.",
    fix: "Deferred until after Stage 3 (D65). Sealed facts move them into the encrypted persona store.",
  },
  {
    id: "i2", severity: "high", check: "reach.routed", domain: "Engineering",
    title: "Skills with no triggers", nodes: 56,
    detail: "56 of 78 engineering, data and product skills have no triggers. Several keep their phrases in description prose, which the router doesn't read.",
    fix: "Move the phrases into metadata.triggers.",
  },
  {
    id: "i3", severity: "high", check: "facts.drift", domain: "Design",
    title: "Two contrast rules with no winner", nodes: 2,
    detail: "One color entry says APCA first; another says WCAG first. Nothing says which one wins.",
    fix: "Record one decision, and mark the other entry as refuted by it.",
  },
  {
    id: "i4", severity: "high", check: "skills.spec", domain: "Data",
    title: "A statistics spoke misreads a p-value", nodes: 1,
    detail: "It describes p = 0.03 as \"97% confident the effect is real\".",
    fix: "Replace the sentence with the correct reading.",
  },
  {
    id: "i5", severity: "medium", check: "frontmatter.portable", domain: "Workspace",
    title: "Version values that YAML reads as numbers", nodes: 7,
    detail: "An unquoted 1.10 reads as the number 1.1 in every YAML reader.",
    fix: "Quote the value.",
    diff: { file: "07-projects/18-bootstrap-generator/SPEC.md", lines: [
      { kind: "context", text: "title: wsx bootstrap generator" },
      { kind: "remove", text: "version: 0.2" },
      { kind: "add", text: "version: \"0.2\"" },
      { kind: "context", text: "status: active" },
    ] },
  },
  {
    id: "i6", severity: "medium", check: "tokens.budget", domain: "Imaging",
    title: "One request loads 14 skills", nodes: 14,
    detail: "A sky-rendering request loads about 23k tokens, of which 4 or 5 skills are needed.",
    fix: "Turn cross-domain prerequisites into on-demand uses edges (D67).",
  },
  {
    id: "i7", severity: "low", check: "skills.description-length", domain: "Workspace",
    title: "Descriptions over 1,024 characters", nodes: 52,
    detail: "The Agent Skills spec caps descriptions at 1,024 characters.",
    fix: "Shorten them, moving routing detail into metadata.triggers (D53).",
  },
];

export const recentJobs = [
  { icon: "radar", name: "Deep scan", detail: "730 files · 639 findings · 35 min", when: "Oct 14" },
  { icon: "fact_check", name: "Standards check", detail: "29 standards · 3 research agents", when: "Oct 14" },
  { icon: "alt_route", name: "Routing oracle", detail: "5,488 requests · 119/119 cases", when: "Oct 14" },
];
