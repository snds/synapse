// Sample data. Personal projects only; scan findings are stated generically. The app shows it
// where the engine has nothing to say yet (batons, jobs), and in a plain browser, where there's
// no engine at all. Each place it appears is marked "Sample".

import { pairingSample } from "./pairing";
import { recoverySample } from "./recovery";
import { coordinationSample } from "./coordination";
import { syncSample } from "./sync";
import { settingsApi } from "@/mock/settings";
import { sampleHarnessAction, sampleHarnessCatalog, sampleHarnesses } from "@/mock/harnesses";
import { sampleHarnessGraph } from "@/mock/harness-graphs";
import { sampleHarnessLastRun } from "@/mock/harness-runs";
import { sampleOverrides } from "@/mock/overrides";
import { sampleAccess, sampleActivity, sampleExplain, sampleIdentities, samplePlan, sampleResolve, sampleRules, sampleSetup } from "@/mock/access";
import type { Issue } from "@/generated/Issue";
import type { Project as GenProject } from "@/generated/Project";
import type { Skill as GenSkill } from "@/generated/Skill";
import type { SavedProposal } from "@/lib/engine";
import type { Overview } from "@/generated/Overview";
import type { Severity } from "@/generated/Severity";
import { worstApi, worstCase } from "@/mock/worst";
import type { McpServer, ToolInfo, ToolJob } from "@/lib/tools";
import { importsApi } from "@/mock/imports";
import { mergeApi } from "@/mock/merge";
import { startApi } from "@/mock/start";
import { previewApi } from "@/mock/preview";
import { interviewApi } from "@/mock/interview";
import { researchApi } from "@/mock/research";
import { chatApi } from "@/mock/chat";
import { signinApi } from "@/mock/signin";
import { adoptApi } from "@/mock/adopt";
import { sourcesApi } from "@/mock/sources";
import { gatherApi } from "@/mock/gather";
import { holdingApi } from "@/mock/holding";
import { harnessAuthorApi } from "@/mock/harness-author";
import { noteCall, patch as patchCases, sampleCase, type Patch } from "@/mock/cases";
import { patch as patchLaneA } from "@/mock/lane-a";
import { patch as patchLaneB } from "@/mock/lane-b";
import { patch as patchLaneC } from "@/mock/lane-c";
import { patch as patchFindings } from "@/mock/findings";
import { patch as patchEditors } from "@/mock/editors";
import { patch as patchCorrections } from "@/mock/corrections";
import { patch as patchCleanup } from "@/mock/cleanup";
import { patch as patchWorkspace } from "@/mock/workspace";

/** What the sample's agent fixes change, as the engine says it (`sy_check::change`). */
const SAMPLE_CHANGE: Record<string, string> = {
  "skills.description-length": "Each description is cut to 1,024 characters or fewer.",
  "facts.markers": "The broken fact marker is fixed, or the fact moves out of the skill into a linked note.",
};

export type { Severity };
export type Health = "ok" | "warning" | "critical";

/** An agent's proposed fix, shown as a diff with Accept and Reject (D84). */
export type Proposal = { file: string; lines: { kind: "context" | "remove" | "add"; text: string }[] };

const day = (iso: string) => Math.floor(Date.parse(iso) / 1000);

/** Batons (D57), as the service's `projects` method returns them. */
export const sampleProjects: GenProject[] = [
  {
    path: "07-projects/26-app/SESSION-STATE.md", title: "This app", modified: day("2026-10-16T18:00:00-07:00"), profile: "personal-solo", persona: "personal",
    fields: {
      current_focus: "Stage 2: app and tray.",
      next_action: "Build the screens on the service's API.",
      last_action: "The service, its local API, conformance and the lock.",
      open_decisions: "None",
      blocked_on: "Signing: an Apple team, and a Windows signing route.",
    },
  },
  {
    path: "07-projects/27-fonts/SESSION-STATE.md", title: "Font manager", modified: day("2026-10-14T12:00:00-07:00"), profile: "personal-solo", persona: "personal",
    fields: { current_focus: "Phase 1 polish after the first user test.", next_action: "Your on-screen check of the title bar and settings.", open_decisions: "None", blocked_on: "nothing" },
  },
  {
    path: "07-projects/28-mail/SESSION-STATE.md", title: "Mail client", modified: day("2026-10-15T09:00:00-07:00"), profile: "personal-solo", persona: "personal",
    fields: { current_focus: "Phase 24 in review.", next_action: "Review the open pull request.", open_decisions: "The new name", blocked_on: "nothing" },
  },
  {
    path: "07-projects/12-graph/SESSION-STATE.md", title: "Node graph editor", modified: day("2026-09-20T09:00:00-07:00"), profile: "work-engineering", persona: "work",
    fields: { current_focus: "Phase 1.", next_action: "The shell, starter nodes and an inspector.", blocked_on: "nothing" },
  },
];

/** Skills, as the service's `skills` method returns them. */
export const sampleSkills: GenSkill[] = [
  { path: "03-skills/design-foundations/SKILL.md", name: "design-foundations", description: "The foundation every design skill builds on.", tier: "foundation", hub: null, domain: "design", triggers: 12 },
  { path: "03-skills/found-color/SKILL.md", name: "found-color", description: "Color science for interfaces.", tier: "foundation", hub: null, domain: "design", triggers: 9 },
  { path: "03-skills/lead-ui-designer/SKILL.md", name: "lead-ui-designer", description: "The UI design hub.", tier: "hub", hub: null, domain: "design", triggers: 20 },
  { path: "03-skills/uid-color-for-ui/SKILL.md", name: "uid-color-for-ui", description: "Color for interfaces: palettes, roles, contrast.", tier: "spoke", hub: "lead-ui-designer", domain: "design", triggers: 8 },
  { path: "03-skills/uid-type-for-ui/SKILL.md", name: "uid-type-for-ui", description: "Type for interfaces: roles, scale and measure.", tier: "spoke", hub: "lead-ui-designer", domain: "design", triggers: 7 },
  { path: "03-skills/uid-motion/SKILL.md", name: "uid-motion", description: "Motion for interfaces: timing, easing and reduced motion.", tier: "spoke", hub: "lead-ui-designer", domain: "design", triggers: 5 },
  { path: "03-skills/design-critique/SKILL.md", name: "design-critique", description: "A structured critique of a design against its brief.", tier: null, hub: null, domain: "design", triggers: 3 },
  { path: "03-skills/eng-foundations/SKILL.md", name: "eng-foundations", description: "The engineering foundation.", tier: "foundation", hub: null, domain: "engineering", triggers: 10 },
  { path: "03-skills/design-engineer/SKILL.md", name: "design-engineer", description: "The hub for building interfaces in code.", tier: "hub", hub: null, domain: "engineering", triggers: 14 },
  { path: "03-skills/de-tokens/SKILL.md", name: "de-tokens", description: "Design tokens in code: names, layers and themes.", tier: "spoke", hub: "design-engineer", domain: "engineering", triggers: 6 },
  { path: "03-skills/uid-handoff/SKILL.md", name: "uid-handoff", description: "Handing a design to engineering.", tier: "spoke", hub: "design-engineer", domain: "design", triggers: 4 },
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
  // The harness change the Harnesses screen's changed run points to (round 3, R4 F16).
  {
    id: "002-harness-research-finding-v2", title: "Harness research.finding v2: allow quotes up to 40 words", why: "an agent proposed loosening the quote limit during run-b3cac6801d909c63",
    created: "2026-10-28T18:57:30-07:00", state: "proposed", files: ["harnesses/research.finding.json"], written: [],
    asked: { by: "codex", title: "Allow longer quotes in research", why: "The limit would go from 25 words to 40." },
    // Its review context and change record (Stage L L1.5, SY-04).
    proposed_with: { needed: true, reason: "a harness criterion changes", parts: [
      { title: "What points at this", items: ["2 harnesses: unicron-build, figma-review"] },
      { title: "Where it relaxes the gate", items: ["c4's threshold moves from 30 to 40 words"] },
    ] },
    record: { origin: "correct", class: "detector", guess: "Findings that quote a participant in full pass the quote check.", test: { type: "repeat", pattern: "quote-length" }, window_days: 14 },
  },
  {
    id: "003-rerun-failed-jobs", title: "Rerun failed GitHub jobs every night", why: "Only the ones that failed for lack of a machine. (proposed by codex through the app)",
    created: "2026-10-28T17:20:00-07:00", state: "proposed", files: [".github/workflows/rerun.yml"], written: [],
    asked: { by: "codex", title: "Rerun failed GitHub jobs every night", why: "Only the ones that failed for lack of a machine." },
    diff: `--- a/.github/workflows/rerun.yml
+++ b/.github/workflows/rerun.yml
@@ -1,3 +1,5 @@
 name: Rerun
 on:
+  schedule:
+    - cron: "0 9 * * *"
   workflow_dispatch:
`,
  },
];

/**
 * Answers the API's methods from the samples above, for a browser with no service behind it. With
 * the worst-case switch on (F3, from the command palette), the worst-case set answers first.
 */
/** The workspace's tools as the service lists them, and two earlier runs (item 7). */
const sampleTools: ToolInfo[] = [
  { name: "workspace-doctor", description: "Checks this machine's workspace setup.", entry: "00-bootstrap/doctor/workspace-doctor.sh", runs: [
    { name: "check", description: "Report only; writes nothing; fails on drift", safety: "read-only", network: true, timeout_s: 120 },
  ] },
  { name: "workspace-harness", description: "One report card for quality, connections and token cost.", entry: "09-tools/workspace-harness.py", runs: [
    { name: "full", description: null, safety: "read-only", network: false, timeout_s: 600 },
  ] },
  { name: "nightly", description: "The workspace's maintenance pass.", entry: "09-tools/nightly.py", runs: [
    { name: "check", description: "Is any generated file out of date?", safety: "read-only", network: false, timeout_s: 300 },
    { name: "rebuild", description: "Rebuilds the generated files", safety: "writes-workspace", network: false, timeout_s: 300 },
  ] },
  { name: "validate-links", description: "Checks every wiki link resolves.", entry: "09-tools/validate-links.py", runs: [
    { name: "check", description: null, safety: "read-only", network: false, timeout_s: 120 },
  ] },
];

/** The MCP servers the sample workspace's agent settings name. */
const sampleMcp: McpServer[] = [
  { name: "playwright", file: ".mcp.json", detail: "npx -y @playwright/mcp", remote: false },
  { name: "github", file: ".mcp.json", detail: "https://api.githubcopilot.com/mcp/", remote: true },
  { name: "figma-context", file: ".cursor/mcp.json", detail: "npx -y figma-context-mcp", remote: false },
];

const sampleJobs: ToolJob[] = [
  {
    id: "run-2", tool: "workspace-harness", run: "full", started: "2026-10-16T17:40:00-07:00", state: "done", safety: "read-only",
    network: false, timeout_s: 600, passed: false, exit_code: 1, timed_out: false, millis: 612_000,
    stdout: "## quality — 46 checks\n  ✓ build-registry.py --check\n  ✗ validate-integrity.py  FAIL  integrity check FAILED — 3 errors\n\nharness: FAIL — 1 failing check(s) across 3 lane(s)\n",
    stderr: "harness: FAIL — 1 failing check(s) across 3 lane(s)\n",
    issues: [{ check: "tokens.budget", severity: "high", summary: "`workspace-harness` run `full` failed (exit 1): harness: FAIL — 1 failing check(s) across 3 lane(s)", fix: "Run the tool by hand to see its full report.", nodes: ["09-tools/workspace-harness.py"] }],
  },
  {
    id: "run-1", tool: "workspace-doctor", run: "check", started: "2026-10-16T09:12:00-07:00", state: "done", safety: "read-only",
    network: true, timeout_s: 120, passed: true, exit_code: 0, timed_out: false, millis: 3_400,
    stdout: "workspace-doctor v3 — 0 MISS, 0 drift\n", stderr: "", issues: [],
  },
];

/** A sample skill's SKILL.md, for the skill page and sheet in the browser: frontmatter and a body. */
function sampleSkillFile(s: GenSkill): { text: string; frontmatter: Record<string, unknown> } {
  const words = s.name.replace(/-/g, " ");
  const metadata: Record<string, unknown> = {
    tier: s.tier,
    triggers: [words, `${s.domain ?? "workspace"} ${s.tier ?? "skill"}`],
    prerequisites: s.hub ? [s.hub] : s.tier === "foundation" ? [] : ["design-foundations"],
    governed_by: s.tier === "cross-cutting" ? [] : ["qa"],
    related: sampleSkills.filter((o) => o.domain === s.domain && o.name !== s.name).slice(0, 2).map((o) => o.name),
  };
  const yaml = (v: unknown) => (Array.isArray(v) ? `[${v.join(", ")}]` : String(v));
  const text = [
    "---",
    `name: ${s.name}`,
    `description: ${s.description}`,
    "metadata:",
    ...Object.entries(metadata).map(([k, v]) => `  ${k}: ${yaml(v)}`),
    "---",
    "",
    `# ${s.name}`,
    "",
    `${s.description} This is sample text: the app shows the real SKILL.md.`,
    "",
    "## When it loads",
    "",
    `A request that mentions ${words} loads it${s.hub ? `, after its hub [[${s.hub}]]` : ""}. Foundations load before hubs, and hubs before spokes.`,
    "",
    "## Procedure",
    "",
    "1. Read the request and the project's baton.",
    "2. Apply the rules below, in order.",
    "3. Run the lenses after the work: [[qa]].",
    "",
    "## Rules",
    "",
    "- **Ground it in the system's own tokens.** Never import another system's conventions.",
    "- **Say what you checked,** and what you could not.",
    "",
  ].join("\n");
  return { text, frontmatter: { name: s.name, description: s.description, metadata } };
}

/** A sample skill's trigger words: its file's `triggers` line, or the ones its built file gives it. */
function sampleTriggers(s: GenSkill): string[] {
  const own = sampleFiles[s.path]?.match(/^\s*triggers:\s*\[?([^\]\n]*)\]?\s*$/m)?.[1];
  const list = own !== undefined ? own.split(",") : (sampleSkillFile(s).frontmatter.metadata as { triggers: string[] }).triggers;
  return list.map((t) => t.trim().toLowerCase()).filter(Boolean);
}

/**
 * New skill in the browser. It refuses as the service's scaffold does: a name that isn't
 * kebab-case or is taken, a hub that isn't a skill, a trigger another skill has.
 */
function sampleSkillCreate(p: Record<string, unknown>): GenSkill {
  const name = String(p.name ?? "").trim();
  const tier = String(p.tier ?? "") as GenSkill["tier"];
  const hub = String(p.hub ?? "").trim() || null;
  const triggers = (Array.isArray(p.triggers) ? p.triggers : []).map((t) => String(t).trim()).filter(Boolean);
  if (!/^[a-z0-9]+(-[a-z0-9]+)*$/.test(name)) throw new Error(`name: “${name}” isn't a skill name: lower-case words joined by hyphens`);
  if (sampleSkills.some((s) => s.name === name)) throw new Error(`name: a skill called ${name} already exists`);
  if (hub && !sampleSkills.some((s) => s.name === hub)) throw new Error(`hub: no skill called ${hub}`);
  for (const t of triggers) {
    const owner = sampleSkills.find((s) => sampleTriggers(s).includes(t.toLowerCase()));
    if (owner) throw new Error(`triggers: “${t}” already loads ${owner.name}`);
  }
  const made: GenSkill = { path: `03-skills/${name}/SKILL.md`, name, description: "", tier, hub, domain: null, triggers: triggers.length };
  sampleSkills.push(made);
  const words = triggers.join(", ");
  sampleFiles[made.path] = ["---", `name: ${name}`, "description: ", "metadata:", `  tier: ${tier}`, ...(hub ? [`  hub: ${hub}`] : []), `  triggers: ${words}`, "---", "", `# ${name}`, ""].join("\n");
  return made;
}

/** What the scaffold answers for a file it planned. */
const sampleMade = (path: string) => ({ path, proposal: { ...sampleProposals[0], id: "007-new", title: `New: ${path}`, files: [path], state: "proposed" }, asks: [] });

/** Runs of agent fixes in the sample: none until one is asked for. */
const sampleFixJobs: unknown[] = [];

/**
 * The sample's answer to one call. Each answer then passes through the sample cases' patch files
 * (mock/cases.ts), in a fixed order: the foundation's, then each lane's. With no case set they
 * pass it on as it came. A lane adds a state to its own file, never to this one.
 */
const PATCHES: Patch[] = [patchCases, patchLaneA, patchLaneB, patchLaneC, patchFindings, patchEditors, patchCorrections, patchWorkspace, patchCleanup];

/** The sample's make-skill offer was put off with "Not now". */
let sampleMakeSkillLater = false;

export function sampleApi(method: string, params: unknown): unknown {
  noteCall(method);
  const p = (params ?? {}) as Record<string, unknown>;
  let answer: unknown;
  let none: unknown;
  try {
    answer = baseSample(method, params);
  } catch (e) {
    // A method only a patch answers: the error stands unless one does.
    none = e;
  }
  const name = sampleCase();
  for (const patch of PATCHES) answer = patch(method, p, answer, name);
  if (answer === undefined && none !== undefined) throw none;
  return answer;
}

function baseSample(method: string, params: unknown): unknown {
  if (worstCase()) {
    const w = worstApi(method, (params ?? {}) as Record<string, unknown>, ordinarySample);
    if (w !== undefined) return w;
  }
  return ordinarySample(method, params);
}

/** This sample device's own settings, kept for the page's life so a change reads back. */
const sampleDevice: { region: string | null; autostart: boolean } = { region: null, autostart: false };

function ordinarySample(method: string, params: unknown): unknown {
  const p = (params ?? {}) as Record<string, unknown>;
  const imported = importsApi(method, p) ?? mergeApi(method, p) ?? startApi(method, p) ?? previewApi(method, p) ?? settingsApi(method, p) ?? signinApi(method, p) ?? chatApi(method, p, sampleProposals) ?? adoptApi(method, p, sampleProposals) ?? gatherApi(method, p, sampleProposals) ?? holdingApi(method, p, sampleProposals) ?? sourcesApi(method, p, sampleProposals) ?? interviewApi(method, p);
  if (imported !== undefined) return imported;
  // Research my public work (L6.3, SY-83).
  const researched = researchApi(method, p);
  if (researched !== undefined) return researched;
  // Making, editing and retiring a harness (L4.6, SY-44).
  const authored = harnessAuthorApi(method, p, sampleProposals);
  if (authored !== undefined) return authored;
  switch (method) {
    case "overview":
      return sampleOverview;
    case "projects":
      return sampleProjects;
    case "skills":
      return sampleSkills;
    case "scaffold": {
      if (p.kind === "skill") return sampleMade(sampleSkillCreate(p).path);
      if (p.kind === "daily") {
        const today = new Date().toISOString().slice(0, 10);
        const path = `05-artifacts/active/daily/${today.slice(0, 4)}/${today}.md`;
        if (sampleFiles[path] !== undefined) return { path, proposal: null, asks: [] };
        sampleFiles[path] = `---\ntitle: ${today}\n---\n\n# ${today}\n\n## Tasks\n### Carried forward\n- [ ] Check the build\n`;
        return sampleMade(path);
      }
      const title = String(p.title ?? "").trim();
      const slug = title.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");
      if (!slug) throw new Error("name: Give the project a name.");
      const taken = sampleProjects.find((x) => x.path.includes(`-${slug}/`));
      if (taken) throw new Error(`name: There's already a project at ${taken.path.split("/")[1]}.`);
      const folder = `07-projects/${40 + sampleProjects.length}-${slug}`;
      sampleProjects.unshift({ ...sampleProjects[0], path: `${folder}/SESSION-STATE.md`, title });
      return sampleMade(`${folder}/README.md`);
    }
    case "history":
      return Array.from({ length: 24 }, (_, i) => ({
        at: new Date(Date.parse("2026-10-16T18:00:00-07:00") - i * 3_600_000).toISOString(),
        critical: 1, high: 52 - Math.min(i, 3), medium: 1, low: 1, info: 6,
      }));
    case "overrides":
      return structuredClone(sampleOverrides);
    case "harnesses":
      // A copy, so a change the sample's actions make reads as new data.
      return structuredClone(sampleHarnesses);
    case "harness_catalog":
      return structuredClone(sampleHarnessCatalog);
    case "harness_graph":
      return sampleHarnessGraph(p.id);
    case "harness_last_run":
      return sampleHarnessLastRun(p.id, p.run);
    case "access":
      return sampleAccess;
    case "access_resolve":
      return sampleResolve(p);
    case "access_identities":
      return sampleIdentities;
    case "access_rules":
      return sampleRules;
    case "access_explain":
      return sampleExplain(p);
    case "access_activity":
      return sampleActivity;
    case "setup":
      return sampleSetup;
    case "setup_plan":
      return samplePlan(p);
    case "setup_apply":
      return { at: 1793041000, label: `--${p.action ?? "install"}-${p.name}`, by: "person", request: p.request ?? null, exit_code: 0, ok: true, output: "installed" };
    case "setup_permit":
      return p.on ? [{ installer: p.name, fingerprint: "f1", granted: 1793041000 }] : [];
    case "setup_dismiss":
      return true;
    case "harness_decide":
    case "harness_intent":
    case "harness_trust_tool":
      return sampleHarnessAction(method, p);
    case "tools":
      return sampleTools;
    case "tool_jobs":
      return sampleJobs;
    case "mcp_servers":
      return sampleMcp;
    case "tool_run": {
      // Sample data can't run anything: the run "ends" at once, as a passed run.
      const tool = String(p.tool), run = String(p.run);
      const job: ToolJob = {
        id: `run-${sampleJobs.length + 1}`, tool, run, started: new Date().toISOString(), state: "done",
        safety: sampleTools.find((x) => x.name === tool)?.runs.find((r) => r.name === run)?.safety ?? "read-only",
        network: false, timeout_s: 300, passed: true, exit_code: 0, timed_out: false, millis: 1800,
        stdout: `${tool} ${run}: sample output (the app runs the real tool)\n`, stderr: "", issues: [],
      };
      sampleJobs.unshift(job);
      return job;
    }
    case "proposals":
      return sampleProposals;
    // The growth loop (L7.1): the samples wait for review; none is on trial yet.
    case "growth":
      return { items: sampleProposals.map((p) => ({ id: p.id, title: p.title, stage: p.state === "proposed" ? "review" : "archived" })), pending: [] };
    // "Make this a skill" (L7.3, SY-52): one routine seen in four sessions, not drafted yet.
    case "make_skill":
      return {
        held: [],
        offers: sampleMakeSkillLater
          ? []
          : [
              {
                key: "ms-1a2b3c4d5e6f7a8b",
                topic: "release notes",
                title: "Make release notes a skill",
                steps: ["Read 06-context/change-ledger.jsonl", "Edit CHANGELOG.md", "Write docs/releases/#-#-#.md", "Edit package.json", "Edit docs/plan/decisions.md"],
                seen: [
                  { session: "cc-1", date: "2026-11-03", app: "Claude Code", project: "26-synapse" },
                  { session: "cx-2", date: "2026-11-07", app: "Codex", project: "32-warpcore" },
                  { session: "cc-3", date: "2026-11-11", app: "Claude Code", project: "29-unicron" },
                  { session: "cu-4", date: "2026-11-14", app: "Cursor", project: "28-lockdown" },
                ],
                state: "new",
                summary: "Same 5 steps in 4 sessions this month.",
              },
            ],
      };
    case "make_skill_later":
      sampleMakeSkillLater = true;
      return { later: p.key };
    case "make_skill_draft":
      throw new Error("Drafting a skill needs the app; in a browser there is no agent.");
    case "draft_fixes": {
      // The sample drafts one automatic fix the first time, then has nothing left to draft.
      if (sampleProposals.some((x) => x.id === "006-drafted")) return { proposal: null, fixed: 0, left: [] };
      const drafted = { ...sampleProposals[0], id: "006-drafted", title: "Quote 2 values YAML readers read differently", why: "drafted on request: 2 automatic fixes", files: ["07-projects/18-bootstrap-generator/SPEC.md", "08-knowledge/example-b.md"], state: "proposed" as const };
      sampleProposals.unshift(drafted);
      return { proposal: drafted, fixed: 2, left: [] };
    }
    case "proposal":
      return { ...(sampleProposals.find((x) => x.id === p.id) ?? sampleProposals[0]), id: String(p.id), diff: sampleProposals.find((x) => x.id === p.id)?.diff ?? sampleDiff };
    case "agent_fix_estimate": {
      // The sample's agent can draft the long descriptions; the broken link needs the rest of the workspace.
      const asks = sampleOverview.issues
        .filter((i) => i.check in SAMPLE_CHANGE && !sampleProposals.some((x) => x.state === "proposed" && x.files.includes(i.nodes[0])))
        .filter((i) => !Array.isArray(p.checks) || (p.checks as string[]).includes(i.check))
        .filter((i) => !Array.isArray(p.paths) || (p.paths as string[]).includes(i.nodes[0]))
        .map((i) => ({ path: i.nodes[0], issues: [{ check: i.check, summary: i.summary, fix: i.fix, change: SAMPLE_CHANGE[i.check] }] }));
      const left_out = [{ path: "06-context/memory/decision-3.md", check: "links.resolve", why: "the right target is elsewhere in the workspace, which the agent doesn't see, so it could only delete the link" }]
        .filter(() => !Array.isArray(p.checks) || (p.checks as string[]).includes("links.resolve"));
      return { files: asks.length, issues: asks.length, tokens: asks.length * 4_100, asks, left_out };
    }
    case "agent_fix": {
      // Sample data runs no agent: the run "ends" at once, drafting every file it was asked about.
      // A bulk fix (`apply`) is made and committed at once; otherwise the fixes wait for review.
      const files = sampleOverview.issues.filter((i) => i.check in SAMPLE_CHANGE).filter((i) => !Array.isArray(p.checks) || (p.checks as string[]).includes(i.check)).map((i) => i.nodes[0])
        .filter((f) => !Array.isArray(p.paths) || (p.paths as string[]).includes(f));
      const apply = p.apply === true;
      const proposal = { ...sampleProposals[0], id: `00${sampleProposals.length + 1}-agent`, title: `Agent fixes for ${files.length} files`, why: "drafted by an agent on your OK; the checks ran before and after, and each file's issues are gone with nothing serious added", files, state: apply ? ("applied" as const) : ("proposed" as const) };
      sampleProposals.unshift(proposal);
      // D192: the sample run goes file by file, two at a time, so the progress shows.
      const job: Record<string, unknown> & { results: unknown[]; in_progress: string[] } = {
        id: `fix-${sampleFixJobs.length + 1}`, started: new Date().toISOString(), state: "running", files: files.length, tokens: files.length * 4_100,
        results: [], drafted: 0, cost_usd: 0, proposal: null, error: null, apply, commit: null, in_progress: files.slice(0, 2), commit_failed: false,
      };
      let next = 2;
      const step = () => {
        const doneNow = job.in_progress.shift();
        if (doneNow) {
          job.results.push({ path: doneNow, state: "drafted", note: "Fixed.", cost_usd: 0.04 });
          job.drafted = job.results.length;
          job.cost_usd = job.results.length * 0.04;
        }
        if (job.state === "running" && next < files.length) job.in_progress.push(files[next++]);
        if (job.in_progress.length > 0) return void setTimeout(step, 700);
        job.state = job.state === "stopping" ? "stopped" : "done";
        job.proposal = proposal;
        job.commit = apply ? "3f9c2a1" : null;
      };
      setTimeout(step, 700);
      sampleFixJobs.unshift(job);
      return { ...job };
    }
    case "agent_fix_jobs":
      return sampleFixJobs.map((j) => ({ ...(j as object) }));
    case "agent_entries":
      return {
        files: [
          { path: "~/.claude.json", apps: ["claude-code"], entries: [{ name: "linear-sy", state: "in place" }, { name: "github-sy", state: "edited" }], written_at: "2026-11-07T10:00:00Z" },
          { path: "~/.cursor/mcp.json", apps: ["cursor", "cursor-cli"], entries: [{ name: "linear-sy", state: "in place" }], written_at: "2026-11-07T10:00:00Z" },
        ],
        health_placed: false,
        keep: false,
        command: "cd ~/workspace && ~/Projects/synapse/target/debug/sy access surfaces --workspace ~/workspace --apply",
      };
    case "integrations":
      return {
        access: {
          policy: { state: "ok" },
          device: "personal-mbp",
          personas: [
            {
              class: "personal",
              rows: [
                { kind: "mcp", name: "linear-sy", service: "linear", identity: "linear-personal", account: "snds", status: "unchecked", status_detail: null, tool_policy: ["Reads and writes allowed"], placed_in: ["claude-code (in place)", "cursor, cursor-cli (in place)"], endpoint: "https://mcp.linear.app/mcp" },
                { kind: "cli", name: "gh", service: "github", identity: "gh-personal", account: "snds", status: "ok", status_detail: null, tool_policy: [], placed_in: [], endpoint: null },
                { kind: "cli", name: "git", service: "github", identity: "gh-personal", account: "snds", status: "ok", status_detail: null, tool_policy: [], placed_in: [], endpoint: null },
              ],
            },
          ],
          not_on_this_device: ["employer"],
        },
        externals: {
          present: true,
          trusted: true,
          hash: "b3:0f1e",
          trust: "sy harness trust-tool ~/workspace externals",
          list: { ok: true, externals: [{ id: "rea", kind: "npm", pinned: "1.4.2", installed: "1.4.2", state: "ok" }] },
        },
      };
    case "externals_plan":
    case "externals_apply": {
      const c = (params ?? {}) as { action?: string; id?: string };
      return {
        ok: true, action: c.action ?? "update", id: c.id ?? "rea", applied: method === "externals_apply",
        plan: [{ op: "fetch", detail: "rea 1.5.0 from npm, integrity sha512-…" }, { op: "write", path: "02-shared-references/externals.json", detail: "pin 1.4.2 → 1.5.0" }],
        plan_sha256: "c".repeat(64), pin: { version: "1.5.0" }, warnings: [], error: null,
      };
    }
    case "hosted_surfaces":
      return {
        items: [
          { key: "connector:claude.ai:linear", title: "claude.ai: the linear connector is off", look: "claude.ai → Settings → Connectors (also /mcp in Claude Code)", state: "ok", checked: "2026-11-01", due: "2026-12-01", problems: [], repos: [] },
          { key: "connector:chatgpt:linear", title: "chatgpt: the linear connector is off", look: "ChatGPT → Settings → Connectors", state: "due", checked: null, due: "2026-11-08", problems: [], repos: [] },
          {
            key: "environment:Default",
            title: "claude-code cloud environment Default: repos, accounts and GitHub connection",
            look: "the vendor's environment settings: its repos and its GitHub connection",
            state: "problem",
            checked: null,
            due: "2026-11-08",
            problems: ["github.com/acme-employer/app needs a GitHub connection that reaches acme-employer, and this environment's reaches only snds"],
            repos: [
              { repo: "github.com/snds/synapse", persona: "personal", identity: "gh-personal", account: "snds", needs: "a GitHub connection that reaches snds", reached: true },
              { repo: "github.com/acme-employer/app", persona: "employer", identity: "gh-employer", account: "sean-acme", needs: "a GitHub connection that reaches acme-employer", reached: false },
            ],
          },
        ],
        file: "~/Library/Application Support/design.snds.sy/access/hosted.toml",
        environments: 1,
        today: "2026-11-08",
      };
    case "hosted_check":
      return { key: String((params as { key?: string } | null)?.key ?? ""), date: "2026-11-08" };
    case "agent_tools_keep":
      return { keep: Boolean((params as { on?: boolean } | null)?.on), placed: ["Claude Code: sy-health placed"] };
    case "agent_tools_remove":
      return { restored: ["~/.claude.json"], entries_removed: [], deleted: ["~/.cursor/mcp.json"], kept: [] };
    case "issue_leave": {
      const ids = p.ids as string[];
      const kept = Object.entries(sampleOverview.left).filter(([id]) => !ids.includes(id));
      sampleOverview.left = Object.fromEntries([...kept, ...(p.until ? ids.map((id) => [id, String(p.until)]) : [])]);
      return { left: sampleOverview.left };
    }
    case "issue_prompt": {
      const id = String((params as { id?: string } | null)?.id ?? "");
      return { prompt: `Fix one issue Synapse found in the workspace at ~/workspace.\n\nIssue ${id}.\n\nChange only what the issue needs, in that one file. If the sy-health tool is connected, call health_submit_fix with issue "${id}" and your edits; Synapse checks it and saves it for review.` };
    }
    case "issue_question":
      return {
        question: "Which note should [[old-decision]] open?",
        choices: [
          { id: "note:06-context/memory/decision-3-naming.md", label: "06-context/memory/decision-3-naming.md" },
          { id: "note:06-context/memory/decision-7.md", label: "06-context/memory/decision-7.md" },
          { id: "remove", label: "Remove the link, keep its words" },
        ],
        any_note: true,
      };
    case "issue_decide": {
      const to = String(p.choice).replace(/^note:/, "");
      const name = to.split("/").pop()!.replace(/\.md$/, "");
      const file = "06-context/memory/decision-3.md";
      const made = {
        ...sampleProposals[0], id: "007-decide", state: "proposed" as const, files: [file],
        title: to === "remove" ? "Remove the link to old-decision" : `Point old-decision at ${name}`,
        why: "Your decision. Only that link changes.",
        diff: `--- a/${file}\n+++ b/${file}\n@@ -3 +3 @@\n-This replaces [[old-decision]].\n+This replaces ${to === "remove" ? "old-decision" : `[[${name}]]`}.\n`,
      };
      sampleProposals.splice(0, sampleProposals.length, made, ...sampleProposals.filter((x) => x.id !== made.id));
      return { proposal: made };
    }
    case "agent_fix_stop": {
      const job = sampleFixJobs.find((j) => (j as { id: string }).id === p.id) as { state: string } | undefined;
      if (job?.state === "running") job.state = "stopping";
      return { stopping: !!job };
    }
    case "commit":
      return { ...(sampleProposals.find((x) => x.id === p.id) ?? sampleProposals[0]), commit: "4b1d2e0" };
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
    case "project_timeline":
      return samplePast(String(p.path));
    case "connected_apps":
      return { warpcore: { here: true, remote: false, url: null } };
    case "handled":
      return { day: "2026-11-30", count: 3, items: ["Kept tools in Cursor", "Kept tools in Claude Code", "Ran the skills installer"] };
    case "pause_state":
    case "resume":
      return { until: null };
    case "pause":
      return { until: new Date(Date.now() + 60 * 60_000).toISOString() };
    case "helper":
    case "helper_download":
    case "helper_remove":
      return { status: "ready", bytes: 1_120_000_000, size: 1_120_000_000, available: true, fits: true, shared: true, last_used: null, error: null, removed: null, down: false };
    case "web_base":
      return { blob: "https://github.com/sample/workspace/blob/", branch: "main", commit: "0123456789abcdef0123456789abcdef01234567" };
    case "project_connections":
      return [
        { kind: "status", label: "Status page", url: "https://claude.ai/artifact/sample", repo: null, path: null },
        { kind: "github", label: "sample/app", url: "https://github.com/sample/app", repo: "sample/app", path: null },
        { kind: "jira", label: "APP-42", url: "https://sample.atlassian.net/browse/APP-42", repo: null, path: null },
        { kind: "checkout", label: "app", url: "https://github.com/sample/app", repo: "sample/app", path: "/Users/sample/Projects/app" },
      ];
    case "project_work":
      return {
        tracker: { kind: "checklist", label: "Checklist", url: null, why: "The project names no tracker, so Synapse's simple checklist is the work list.", unfinished: null },
        reports: [{
          repo: "/Users/sample/Projects/app",
          base: "origin/main",
          places: [
            { name: "main", kind: "worktree", path: "/Users/sample/Projects/app", branch: "main", ahead: 0, behind: 0, changed: [], uncommitted: [], last_commit: "2026-10-16T18:00:00Z" },
            { name: "claude/tray-colors", kind: "worktree", path: "/Users/sample/Projects/app/.claude/worktrees/tray-colors", branch: "claude/tray-colors", ahead: 2, behind: 1, changed: ["src/tray.rs", "docs/decisions.md"], uncommitted: ["src/tray.rs"], last_commit: "2026-10-16T19:00:00Z" },
            { name: "origin/claude/settings", kind: "remote", path: null, branch: "claude/settings", ahead: 1, behind: 0, changed: ["docs/decisions.md", "src/settings.rs"], uncommitted: [], last_commit: "2026-10-16T20:00:00Z" },
          ],
          collisions: [
            { kind: "same-file", level: "collision", places: ["claude/tray-colors", "origin/claude/settings"], files: ["docs/decisions.md"], id: null, what: "1 file is changed in claude/tray-colors and origin/claude/settings.", fix: "Let one place finish and merge first; the other waits, or moves its change to other files." },
            { kind: "same-number", level: "collision", places: ["claude/tray-colors", "origin/claude/settings"], files: ["docs/decisions.md"], id: "D12", what: "D12 is added in claude/tray-colors and origin/claude/settings (docs/decisions.md).", fix: "Keep D12 in the place that merges first; the others take the next free number after rebasing." },
          ],
        }],
        sessions: [
          {
            session: { id: "cc-7f3a", repo: "/Users/sample/Projects/app/.git", worktree: "/Users/sample/Projects/app/.claude/worktrees/tray-colors", branch: "claude/tray-colors", surface: "claude-code", agent: "claude", model: null, item: "i-screens", pr: null, started: 1_760_637_600, heartbeat: 1_760_641_200, attended: 1_760_641_000, pinned: false, ended: null,
              work: "checklist:/Users/sample/Workspace/07-projects/26-app/checklist.md",
              rank: { item: "i-screens", title: "Build the screens on the service's API", status: "doing", critical: 1, goal: "g-stage2", goal_title: "Stage 2: app and tray", goal_index: 0, goals_open: 1, at: 1_760_641_200 } },
            state: "active",
            claims: [{ session: "cc-7f3a", kind: "paths", values: ["src/tray.rs"], at: 1_760_637_700 }],
            score: { factors: [
              { key: "word", value: 0, words: "no" }, { key: "attended", value: 1, words: "a prompt in the last 15 minutes" },
              { key: "critical", value: 1, words: "1 open item waits on i-screens" }, { key: "goal", value: 1, words: "i-screens is in the current goal, Stage 2: app and tray" },
              { key: "done", value: 0, words: "no pull request" }, { key: "risk", value: 0, words: "nothing uncommitted there" },
              { key: "unreachable", value: 0, words: "registered, so it can be paused" }, { key: "first", value: 1_760_637_700, words: "since 2025-10-16 18:01 UTC" },
            ] },
            paused: [],
          },
          {
            session: { id: "cursor-91be", repo: "/Users/sample/Projects/app/.git", worktree: "/Users/sample/Projects/app", branch: "main", surface: "cursor", agent: "codex", model: "gpt-5", item: null, pr: null, started: 1_760_639_000, heartbeat: 1_760_640_900, attended: null, pinned: false, ended: null, work: null, rank: null },
            state: "active",
            claims: [],
            score: { factors: [
              { key: "word", value: 0, words: "no" }, { key: "attended", value: 0, words: "no recent prompt" },
              { key: "critical", value: 0, words: "no item named" }, { key: "goal", value: 0, words: "no item named" },
              { key: "done", value: 0, words: "no pull request" }, { key: "risk", value: 0, words: "nothing uncommitted there" },
              { key: "unreachable", value: 0, words: "registered, so it can be paused" }, { key: "first", value: 1_760_639_000, words: "since 2025-10-16 18:43 UTC" },
            ] },
            paused: [{ session: "cursor-91be", path: "src/tray.rs", holder: "cc-7f3a", why: "cc-7f3a continues on someone is there (cc-7f3a: a prompt in the last 15 minutes; cursor-91be: no recent prompt)." }],
          },
        ],
        events: [
          { at: 1_760_640_900, repo: "/Users/sample/Projects/app/.git", kind: "paused", session: "cursor-91be", what: "cursor-91be: writes to src/tray.rs paused. cc-7f3a continues on someone is there." },
          { at: 1_760_637_700, repo: "/Users/sample/Projects/app/.git", kind: "claim", session: "cc-7f3a", what: "cc-7f3a claimed paths: src/tray.rs" },
        ],
        work: {
          source: "checklist",
          from: "07-projects/26-app/checklist.md",
          goals: [{ id: "g-stage2", title: "Stage 2: app and tray", done: "every screen reads the service" }],
          items: [
            { id: "i-service", title: "The service and its local API", status: "done", goal: "g-stage2", needs: [], priority: null, pr: "sample/app#28", ask: null, paths: [], url: null, line: 5, blocked_by: [], next: false, dependents: 0 },
            { id: "i-screens", title: "Build the screens on the service's API", status: "doing", goal: "g-stage2", needs: ["i-service"], priority: null, pr: null, ask: null, paths: [], url: null, line: 6, blocked_by: [], next: true, dependents: 1 },
            { id: "i-signing", title: "Sign the Mac and Windows builds", status: "waiting", goal: "g-stage2", needs: [], priority: null, pr: null, ask: "sean", paths: [], url: null, line: 7, blocked_by: [], next: false, dependents: 0 },
            { id: "i-tray", title: "Tray colors follow health", status: "open", goal: "g-stage2", needs: ["i-screens"], priority: null, pr: null, ask: null, paths: ["src/tray.rs"], url: null, line: 8, blocked_by: ["i-screens"], next: false, dependents: 0 },
          ],
          problems: [],
        },
        has_view: true,
        asks: {
          from: "07-projects/26-app/asks.md",
          decisions: null,
          copies: "github:sample/app",
          logins: { sean: "sean-sample" },
          problems: [{ level: "note", what: "a-name: a decision with no options listed" }],
          asks: [
            { id: "a-updates", question: "Where are updates published? The repo is private, so its releases can't serve the updater", kind: "decide", status: "open", who: "sean", since: "2026-10-06", from: "session:cc-7f3a", blocks: ["i-signing"], goal: null, refs: [], options: ["a public releases repo", "a Cloudflare bucket", "a Pages site"], rec: "a public releases repo", answer: null, by: null, via: null, answered: null, reason: null, decision: null, copy: null, line: 3, age_days: 10 },
            { id: "a-name", question: "The public name (the trademark check isn't done)", kind: "decide", status: "open", who: "sean", since: "2026-10-14", from: null, blocks: [], goal: null, refs: [], options: [], rec: null, answer: null, by: null, via: null, answered: null, reason: null, decision: null, copy: null, line: 5, age_days: 2 },
            { id: "a-d101", question: "Confirm or change D101–D105 (work proceeds on them)", kind: "answer", status: "open", who: "sean", since: "2026-10-01", from: null, blocks: [], goal: null, refs: [], options: [], rec: null, answer: null, by: null, via: null, answered: null, reason: null, decision: null, copy: "https://github.com/sample/app/discussions/4", line: 7, age_days: 15 },
            { id: "a-cloud", question: "Try resuming to the cloud once", kind: "do", status: "open", who: "sean", since: "2026-10-12", from: null, blocks: [], goal: null, refs: [], options: [], rec: null, answer: null, by: null, via: null, answered: null, reason: null, decision: null, copy: null, line: 9, age_days: 4 },
            { id: "a-apple", question: "Apple Developer Program: emailed Apple support", kind: "wait", status: "open", who: "apple", since: "2026-10-08", from: null, blocks: ["i-signing"], goal: null, refs: [], options: [], rec: null, answer: null, by: null, via: null, answered: null, reason: null, decision: null, copy: null, line: 11, age_days: 8 },
            { id: "a-palette", question: "Do the tray's health colors follow the app's palette, or the system's accent colors?", kind: "decide", status: "open", who: "sean", since: "2026-10-15", from: "session:cc-7f3a", blocks: ["i-tray"], goal: null, refs: ["docs/design/tray.md#colors", "decisions.md#d12"], options: ["the app's palette", "the system's accents"], rec: "the app's palette", answer: null, by: null, via: null, answered: null, reason: null, decision: null, copy: null, line: 13, age_days: 1 },
            { id: "a-icons", question: "Which icon set does the tray use?", kind: "decide", status: "answered", who: "sean", since: "2026-10-02", from: null, blocks: [], goal: null, refs: [], options: ["Carbon", "SF Symbols"], rec: "Carbon", answer: "Carbon, same as the app.", by: "sean", via: "app", answered: "2026-10-03", reason: null, decision: "D12", copy: null, line: 15, age_days: 14 },
          ],
        },
        // A harness run the gate recorded for this project, waiting on a person (plan 14 §12.3).
        runs: [{ run: "run-c517c0ba11a5a24b", harness: "visual-qa.literal", task: "check the settings screen against the reference", criteria: ["c2", "c3", "c4", "c5"], item: "i-tray", at: "2026-10-28T18:57:43-07:00", age_days: 0 }],
        // A finding only the owner can settle, as an ask (L3.9): worked out from the checks, never written.
        checks: [{ id: "chk-3f2a9c1d", folder: "07-projects/26-app", baton: "07-projects/26-app/SESSION-STATE.md", project: true, kind: "do", question: "07-projects/26-app/SESSION-STATE.md has no Next action in its Live handoff.", fix: "Write the very next action under Live handoff.", check: "projects.next-action", rule: "layout:07-projects/*/SESSION-STATE.md", delivery: "live", refs: ["07-projects/26-app/SESSION-STATE.md"], since: "2026-11-16", age_days: 0 }],
        // The service's working order (plan 14 §12.4): a-palette's item collides with cc-7f3a's
        // claim on src/tray.rs, so it moves to the top of its goal.
        order: [
          { kind: "ask", id: "a-palette", goal: "g-stage2", above: "i-tray", before: { session: "cc-7f3a", label: "claude/tray-colors", item: "i-tray", why: "claimed src/tray.rs" } },
          { kind: "run", id: "run-c517c0ba11a5a24b", goal: "g-stage2", above: "i-tray", before: { session: "cc-7f3a", label: "claude/tray-colors", item: "i-tray", why: "claimed src/tray.rs" } },
          { kind: "item", id: "i-service", goal: "g-stage2", above: null, before: null },
          { kind: "item", id: "i-screens", goal: "g-stage2", above: null, before: null },
          { kind: "ask", id: "a-updates", goal: "g-stage2", above: "i-signing", before: null },
          { kind: "ask", id: "a-apple", goal: "g-stage2", above: "i-signing", before: null },
          { kind: "item", id: "i-signing", goal: "g-stage2", above: null, before: null },
          { kind: "item", id: "i-tray", goal: "g-stage2", above: null, before: null },
          { kind: "ask", id: "a-d101", goal: null, above: null, before: null },
          { kind: "ask", id: "a-cloud", goal: null, above: null, before: null },
          { kind: "ask", id: "a-name", goal: null, above: null, before: null },
        ],
        has_asks_view: false,
        decisions: { place: "checkout", file: "docs/decisions.md", dir: "/Users/sample/Projects/app" },
        unread: [],
      };
    case "ask_ref": {
      // A reference's doc (plan 14 §12.5). The tray note has its anchor; D12's row is in the
      // repository's log, not the workspace's, so that anchor is missing here.
      const ref = String(p.ref);
      const [file, anchor] = ref.split("#");
      const docs: Record<string, string> = {
        "docs/design/tray.md": "# The tray\n\nThe tray shows the workspace's health at a glance, and opens the app on a click.\n\n## Where it sits\n\nIn the menu bar on a Mac, in the notification area on Windows.\n\n## Colors <a name=\"colors\"></a>\n\nThe icon takes the health color: calm when nothing waits, amber when something needs you, red when a check fails.\nWhich palette those colors come from is still open: the app's own, or the system's accent colors.\n\n## Clicks\n\nA click opens Home. A right click shows the menu.\n",
        "decisions.md": "# Decisions — This app\n\n| ID | Date | Decision |\n|---|---|---|\n| D10 <a name=\"d10\"></a> | 2026-09-30 | The service runs on its own. |\n| D11 <a name=\"d11\"></a> | 2026-10-01 | One window, with a tray. |\n",
      };
      const text = docs[file];
      if (text == null) throw new Error(`${file} isn't in the workspace or the project's repository`);
      const n = anchor ? text.split("\n").findIndex((l) => l.includes(`name="${anchor}"`)) : -1;
      return { place: "workspace", file: file === "decisions.md" ? "07-projects/26-app/decisions.md" : file, dir: null, text, anchor: anchor ?? null, line: n >= 0 ? n + 1 : null };
    }
    case "ask_answer":
      return {
        proposal: { id: "011-answer", title: `Answer ${String(p.id)} in 07-projects/26-app/asks.md`, why: "answered by sean in the app, quoted word for word; a decision becomes D13 (plan 14 §4.1)", created: "2026-10-16T20:00:00Z", state: "proposed", files: ["07-projects/26-app/asks.md"], written: [],
          diff: `--- a/07-projects/26-app/asks.md\n+++ b/07-projects/26-app/asks.md\n@@ -3,3 +3,4 @@\n-- [ ] Where are updates published? <a name="a-updates"></a>\n+- [x] Where are updates published? <a name="a-updates"></a>\n   <!-- sy:ask id=a-updates kind=decide who=sean since=2026-10-06 by=sean via=app answered=2026-10-16 decision=D13\n+       answer="${String(p.answer)}" -->\n` },
        decision: String(p.id) === "a-updates" || String(p.id) === "a-name"
          ? { id: "D13", row: `| D13 <a name="d13"></a> | 2026-10-16 | **Decided by sean 2026-10-16, via app:** Where are updates published? "${String(p.answer)}" | Asked 2026-10-06 (ask \`a-updates\`); recommended: a public releases repo. | a Cloudflare bucket; a Pages site |`, log: { place: "checkout", file: "docs/decisions.md", dir: "/Users/sample/Projects/app" } }
          : null,
      };
    case "ask_drop":
      return { id: "012-drop", title: `Drop ${String(p.id)} in 07-projects/26-app/asks.md`, why: `dropped by sean: "${String(p.reason)}" (plan 14 §4.1)`, created: "2026-10-16T20:00:00Z", state: "proposed", files: ["07-projects/26-app/asks.md"], written: [],
        diff: `--- a/07-projects/26-app/asks.md\n+++ b/07-projects/26-app/asks.md\n@@ -9,2 +9,3 @@\n - [ ] Try resuming to the cloud once <a name="a-cloud"></a>\n-  <!-- sy:ask id=a-cloud kind=do who=sean since=2026-10-12 -->\n+  <!-- sy:ask id=a-cloud kind=do status=dropped who=sean since=2026-10-12 by=sean answered=2026-10-16\n+       reason="${String(p.reason)}" -->\n` };
    case "asks_view":
      return null;
    case "asks_copy":
      return {
        proposal: { id: "013-copies", title: "Link 2 asks' copies on GitHub", why: "copies are on for this project (plan 14 §6); the asks file stays the source of truth", created: "2026-10-16T20:00:00Z", state: "proposed", files: ["07-projects/26-app/asks.md"], written: [],
          diff: `--- a/07-projects/26-app/asks.md\n+++ b/07-projects/26-app/asks.md\n@@ -3,2 +3,2 @@\n - [ ] Where are updates published? <a name="a-updates"></a>\n-  <!-- sy:ask id=a-updates kind=decide who=sean since=2026-10-06 blocks=i-signing\n+  <!-- sy:ask id=a-updates kind=decide who=sean since=2026-10-06 blocks=i-signing copy=https://github.com/sample/app/discussions/5\n` },
        report: {
          made: [
            { id: "a-updates", kind: "discussion", url: "https://github.com/sample/app/discussions/5", recorded: false },
            { id: "a-cloud", kind: "issue", url: "https://github.com/sample/app/issues/31", recorded: false },
          ],
          notes: [],
        },
      };
    case "asks_sync":
      return {
        found: [{ id: "a-d101", words: "Confirmed, all five stand.", by: "sean", url: "https://github.com/sample/app/discussions/4#discussioncomment-2" }],
        notes: [],
      };
    case "session_pin":
      return true;
    case "pair_start":
    case "pair_state":
    case "pair_confirm":
    case "pair_cancel":
    case "pair_undo":
    case "devices":
    case "device_remove":
      return pairingSample(method, p);
    case "pair_answer":
      return pairingSample("pair_start", p);
    // The Coordination place and sync (L5.19).
    case "coord_sessions":
    case "coord_claims":
    case "coord_collision":
    case "coord_handoffs":
    case "coord_family":
    case "handoff_offer":
    case "handoff_cancel":
      return coordinationSample(method, p);
    case "relay_state":
    case "relay_choose":
    case "relay_forget":
    case "relay_bundles":
    case "transport_status":
    case "server_check":
    case "server_update":
    case "server_rollback":
      return syncSample(method, p);
    case "recovery_state":
    case "recovery_make":
    case "recovery_words":
    case "recovery_print":
    case "recovery_save":
    case "recovery_copy":
      return recoverySample(method, p);
    case "work_add":
      return { id: "009-add-item", title: `Add an item to 07-projects/26-app/checklist.md`, why: "requested, placed after what it needs, then by goal and priority (plan 13 §4.2)", created: "2026-10-16T20:00:00Z", state: "proposed", files: ["07-projects/26-app/checklist.md"], written: [],
        diff: `--- a/07-projects/26-app/checklist.md\n+++ b/07-projects/26-app/checklist.md\n@@ -7,3 +7,4 @@\n - [ ] Sign the Mac and Windows builds <!-- sy:item id=i-signing status=waiting ask=sean -->\n - [ ] Tray colors follow health <!-- sy:item id=i-tray needs=i-screens -->\n+- [ ] ${String(p.title)} <a name="i-new"></a> <!-- sy:item id=i-new goal=g-stage2 -->\n` };
    case "work_view":
      return { id: "010-update-view", title: "Update the next items in 07-projects/26-app/SESSION-STATE.md", why: "the checklist work list changed (plan 13 §4.3)", created: "2026-10-16T20:00:00Z", state: "proposed", files: ["07-projects/26-app/SESSION-STATE.md"], written: [],
        diff: "--- a/07-projects/26-app/SESSION-STATE.md\n+++ b/07-projects/26-app/SESSION-STATE.md\n@@ -12,3 +12,3 @@\n <!-- sy:view next-items -->\n-- [The service and its local API](checklist.md#i-service)\n+- [Build the screens on the service's API](checklist.md#i-screens)\n <!-- /sy:view -->\n" };
    case "project_checks":
      return {
        projects: [{
          project: { folder: "07-projects/26-app", title: "This app", baton: "07-projects/26-app/SESSION-STATE.md", project: true, findings: [] },
          asks: [],
          filed: null,
        }],
        closed: [],
      };
    case "project_worklist":
      return { source: "github", from: String(p.repo), goals: [], items: [], problems: [] };
    case "project_tickets":
      return [
        { kind: "issue", number: 12, title: "The tray icon stays amber after the last issue is fixed", url: "https://github.com/sample/app/issues/12", updated: "2026-10-16T20:00:00Z", labels: ["bug"] },
        { kind: "pull", number: 31, title: "Settings: sections for connections", url: "https://github.com/sample/app/pull/31", updated: "2026-10-16T18:00:00Z", labels: [] },
      ];
    case "open_url":
      window.open(String(p.url), "_blank", "noopener");
      return true;
    case "resume_launch":
      throw new Error("Starting an agent needs the app; in a browser, copy the prompt instead.");
    case "profile":
      return { name: "Sample Person", user: "sample", device: "Sample Mac", system: "macos" };
    case "settings":
      return {
        region: { locale: sampleDevice.region ?? "en-US", time_zone: "America/Los_Angeles", source: sampleDevice.region ? "setting" : "system" },
        region_setting: sampleDevice.region,
        autostart: sampleDevice.autostart,
        lock: { available: false, locked: false, method: null, idle_s: 900 },
      };
    case "set_region":
      sampleDevice.region = typeof p.region === "string" ? p.region : null;
      return { locale: sampleDevice.region ?? "en-US", time_zone: "America/Los_Angeles", source: sampleDevice.region ? "setting" : "system" };
    case "autostart":
      if (typeof p.on === "boolean") sampleDevice.autostart = p.on;
      return sampleDevice.autostart;
    case "memory": {
      // Memory as records: one standing record, then the newest first while they fit the budget.
      const budget = Number(p.budget ?? 4000);
      const rows = [
        { name: "units", description: "Sizes are in px in specs and rem in code; never mix them in one file.", kind: "fact", standing: true },
        { name: "review-before-land", description: "Changes go to a person for review before they land on main.", kind: "feedback", standing: true },
        { name: "token-tiers", description: "Tokens are global, then semantic, then component; components never read globals.", kind: "decision", standing: false },
        { name: "figma-library", description: "The shared Figma library is the source for every component's anatomy.", kind: "reference", standing: false },
        { name: "release-day", description: "Releases go out on Tuesdays, never before a holiday.", kind: "fact", standing: false },
        ...Array.from({ length: 40 }, (_, k) => ({ name: `decision-${k + 1}`, description: `An older decision about naming tokens and components, kept with its reasons and the date it was made (${k + 1}).`, kind: "decision", standing: false })),
      ];
      let used = 0;
      const records = rows.map((r, k) => {
        const line = `- [${r.kind}] ${r.name}: ${r.description}`;
        const tokens = Math.round((line.length + 1) / 4);
        const loads = r.standing || used + tokens <= budget;
        if (loads) used += tokens;
        return { ...r, path: `06-context/memory/${r.name}.md`, tokens, loads, modified: 1_790_000_000 - k * 3600, line };
      });
      return {
        dir: "06-context/memory", budget, used,
        records: records.map(({ line: _line, ...r }) => r),
        preview: records.filter((r) => r.loads).map((r) => r.line).join("\n"),
      };
    }
    case "load_chain": {
      // A Codex-like chain: its own file, the root's contract, then a project's, cut at a shared limit.
      const folder = String(p.folder ?? ".");
      const files = [
        { level: "user", folder: "", path: "~/.claude/CLAUDE.md", bytes: 1840, limit_bytes: null, loaded_bytes: 1840, cut: false, limit_shared: false, replaced_by: null, counted: false, imports: [] },
        { level: "folder", folder: ".", path: "CLAUDE.md", bytes: 5210, limit_bytes: null, loaded_bytes: 5210, cut: false, limit_shared: false, replaced_by: null, counted: false,
          imports: [{ path: "AGENTS.md", bytes: 21480, counted: false }] },
        { level: "folder", folder: ".", path: "AGENTS.md", bytes: 21480, limit_bytes: null, loaded_bytes: 0, cut: false, limit_shared: false, replaced_by: null, counted: true, imports: [] },
        ...(folder === "." ? [] : [
          { level: "folder", folder, path: `${folder}/AGENTS.md`, bytes: 41200, limit_bytes: 32768, loaded_bytes: 32768, cut: true, limit_shared: false, replaced_by: null, counted: false, imports: [] },
        ]),
      ];
      const loaded = files.reduce((n, f) => n + f.loaded_bytes + f.imports.reduce((m, i) => m + (i.counted ? 0 : i.bytes ?? 0), 0), 0);
      return { surface: String(p.surface ?? "claude-code"), label: "Claude Code", folder, files, loaded_bytes: loaded, cut: files.filter((f) => f.cut).length };
    }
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
    case "impact": {
      const impact = {
        fact: String(p.fact),
        home: { path: "brand/brand.json", home: "json", value: "Quokka" },
        slots: [["06-context/overview.md", 3, "Quokka", true], ["03-skills/uid-color-for-ui/SKILL.md", 12, "Quokka", true]],
        views: [["06-context/overview.md", 9, "projects-active"]],
        mentions: [["07-projects/26-quokka/README.md", 2]],
        history: [["06-context/session-log.md", 4]],
      };
      const proposal = p.value === undefined ? null : { ...sampleProposals[0], id: "005-set-name", title: `Set ${String(p.fact)}`, files: ["brand/brand.json", "06-context/overview.md"], state: "proposed" };
      return { impact, proposal };
    }
    case "rename": {
      const to = String(p.to);
      if (sampleFiles[to] !== undefined) throw new Error(`There's already a ${to}.`);
      const diff = `--- a/${to}\n+++ b/${to}\n@@ -0,0 +1 @@\n+# Moved\n--- a/AGENTS.md\n+++ b/AGENTS.md\n@@ -1 +1 @@\n-See [[old]].\n+See [[new]].\n`;
      return { links: 3, files: 2, proposal: { ...sampleProposals[0], id: "006-rename", title: `Move ${String(p.path)} to ${to}`, files: [to, String(p.path), "AGENTS.md"], state: "proposed", diff } };
    }
    case "graph":
      return sampleGraph();
    case "undo":
      return { ...sampleProposals[0], state: "undone" };
    case "files":
      return Object.keys(sampleFiles).map((path) => ({
        path, title: null, node_type: path.endsWith("SKILL.md") ? "skill" : "note", class: "typed", size: sampleFiles[path].length,
      }));
    case "file": {
      const path = String(p.path);
      const made = sampleSkills.find((s) => s.path === path && sampleFiles[path] === undefined);
      const built = made ? sampleSkillFile(made) : null;
      const text = built?.text ?? sampleFiles[path];
      if (text === undefined) return { file: null, readonly: `${path}: not found`, node: null, issues: [], form: null };
      const skill = path.endsWith("SKILL.md");
      return {
        file: { path, text, ending: "\n", bom: false, hash: `sample-${text.length}` },
        readonly: null,
        node: { type: skill ? "skill" : "note", id: skill ? "s-ui-color" : null, title: null, class: "typed", frontmatter: built?.frontmatter ?? null, fm_error: null },
        issues: skill ? [sampleOverview.issues[1]] : [],
        form: skill ? [
          { key: "name", kind: "text", options: [], required: true, description: null },
          { key: "description", kind: "long", options: [], required: true, description: null },
          { key: "metadata.tier", kind: "choice", options: ["foundation", "hub", "spoke", "cross-cutting"], required: true, description: null },
          { key: "metadata.triggers", kind: "commas", options: [], required: false, description: "Comma-separated text, used where the Agent Skills spec allows only text values." },
        ] : null,
      };
    }
    case "save": {
      // A sample of the merge: text with "CONFLICT" in it acts as if the disk changed the same line.
      const text = String(p.text);
      if (text.includes("CONFLICT")) {
        const base = String(p.base_text ?? "");
        const theirs = base.replace("Pick **roles**", "Pick **semantic roles**");
        const lines = (t: string) => t.split(/(?<=\n)/);
        const [b, m, th] = [lines(base), lines(text), lines(theirs)];
        const chunks = b.map((line, i) =>
          m[i] === line && th[i] === line ? { kind: "same", text: line }
          : m[i] === line ? { kind: "same", text: th[i] }
          : th[i] === line ? { kind: "same", text: m[i] }
          : { kind: "conflict", base: line, mine: m[i] ?? "", theirs: th[i] ?? "" },
        );
        return { outcome: "moved", current: { path: p.path, text: theirs, ending: "\n", bom: false, hash: "sample-theirs" }, merge: { chunks } };
      }
      sampleFiles[String(p.path)] = text;
      return { outcome: "written", hash: `sample-${text.length}` };
    }
    case "frontmatter": {
      const text = String(p.text);
      if (p.key === undefined) {
        // A rough reading of simple `key: value` lines, enough for the sample form.
        const values: Record<string, unknown> = {};
        let parent: string | null = null;
        for (const line of text.split("\n").slice(1)) {
          if (line === "---") break;
          const m = /^(\s*)([\w-]+):\s*(.*)$/.exec(line);
          if (!m) continue;
          if (m[1] && parent) (values[parent] as Record<string, unknown>)[m[2]] = m[3];
          else if (m[3] === "") { parent = m[2]; values[parent] = {}; }
          else { parent = null; values[m[2]] = m[3]; }
        }
        return { values, error: null };
      }
      const key = String(p.key).split(".").pop()!;
      return { text: text.replace(new RegExp(`^(\\s*${key}:).*$`, "m"), `$1 ${String(p.value ?? "")}`) };
    }
    // The routing suite in the one Health scan (D134, D276): a sample run that passes.
    case "routing_test":
    case "routing_last":
      return {
        when: new Date().toISOString(), by: "demand", full: true, millis: 2400, status: "warn", failed: 0, warned: 4,
        accepted: 1, exceptions: 1, families: {}, metrics: {}, findings: [], issues: [],
        metric: { metric: 21, name: "Routing correctness", passed: true, short: [] },
      };
    case "backlinks":
      return [{ source: "03-skills/lead-ui-designer/SKILL.md", kind: "link", origin: "body" }];
    default:
      throw new Error(`${method} has no sample answer`);
  }
}

/** A small workspace-shaped graph: two skill areas with hubs and spokes, memories and knowledge. */
function sampleGraph() {
  const day = 86400;
  const now = Math.floor(Date.parse("2026-10-16T12:00:00Z") / 1000);
  const nodes: { path: string; label: string; node_type: string; tier: string | null; domain: string | null; area: string | null; hub: string | null; modified: number; issues: number }[] = [];
  const edges: { source: string; target: string; kind: string }[] = [];
  for (const [area, hub, spokes] of [["color", "lead-ui-designer", ["uid-color-for-ui", "found-color", "dark-mode", "palette", "contrast"]], ["type", "typography-hub", ["type-scale", "font-pairing", "line-length"]]] as const) {
    const hubPath = `03-skills/${hub}/SKILL.md`;
    nodes.push({ path: hubPath, label: hub, node_type: "skill", tier: "hub", domain: "design", area, hub: null, modified: now - 2 * day, issues: 0 });
    spokes.forEach((s, i) => {
      const path = `03-skills/${s}/SKILL.md`;
      nodes.push({ path, label: s, node_type: "skill", tier: "spoke", domain: "design", area, hub: hubPath, modified: now - i * 20 * day, issues: i === 0 ? 1 : 0 });
      edges.push({ source: path, target: hubPath, kind: "hub" });
      if (i > 0) edges.push({ source: path, target: `03-skills/${spokes[i - 1]}/SKILL.md`, kind: "related" });
    });
  }
  edges.push({ source: "03-skills/uid-color-for-ui/SKILL.md", target: "03-skills/found-color/SKILL.md", kind: "prerequisite" });
  for (let k = 0; k < 14; k++) {
    const path = `06-context/memory/decision-${k}.md`;
    nodes.push({ path, label: `decision-${k}`, node_type: "memory", tier: null, domain: null, area: null, hub: null, modified: now - k * 9 * day, issues: k === 3 ? 2 : 0 });
    edges.push({ source: path, target: "03-skills/lead-ui-designer/SKILL.md", kind: "link" });
  }
  for (let k = 0; k < 8; k++) {
    const path = `08-knowledge/note-${k}.md`;
    nodes.push({ path, label: `note-${k}`, node_type: "knowledge", tier: null, domain: null, area: null, hub: null, modified: now - k * 30 * day, issues: 0 });
    edges.push({ source: path, target: `06-context/memory/decision-${k}.md`, kind: k % 2 ? "builds-on" : "link" });
  }
  // Two files nothing links to: one the clean-up scan speaks to, one that only needs a link.
  nodes.push({ path: "03-skills/fw-dojo/SKILL.md", label: "fw-dojo", node_type: "skill", tier: "spoke", domain: "design", area: "type", hub: null, modified: now - 200 * day, issues: 0 });
  nodes.push({ path: "08-knowledge/loose-thought.md", label: "loose-thought", node_type: "knowledge", tier: null, domain: null, area: null, hub: null, modified: now - day, issues: 0 });
  return { nodes, edges, unresolved: 3 };
}

/** A few files for the Library in a plain browser. Saving changes them here only. */
const sampleFiles: Record<string, string> = {
  "03-skills/uid-color-for-ui/SKILL.md": `---
name: uid-color-for-ui
description: Color for interfaces, from roles to contrast.
metadata:
  id: s-ui-color
  tier: spoke
  hub: lead-ui-designer
  triggers: dark mode, palette, contrast
---
# Color for UI

Pick **roles** before values for <!-- sy:fact n-22222222.name -->Quokka<!-- /sy:fact -->. See [[found-color]] and [[lead-ui-designer]].

## Contrast

Text needs *at least* 4.5:1 against its surface. Check with \`a11y-visual\`.

\`\`\`
# not a heading, just code
\`\`\`
`,
  "03-skills/found-color/SKILL.md": "---\nname: found-color\ndescription: Color foundations.\nmetadata:\n  id: s-found-color\n  tier: foundation\n---\n# Color foundations\n",
  "03-skills/lead-ui-designer/SKILL.md": "---\nname: lead-ui-designer\ndescription: The UI design hub.\nmetadata:\n  id: s-lead-ui\n  tier: hub\n---\n# Lead UI designer\n\nSpokes: [[uid-color-for-ui]].\n",
  "06-context/CRITICAL_FACTS.md": "# Critical facts\n\nThe workspace is the source of truth.\n",
  "AGENTS.md": "# AGENTS.md\n\nThe rules every agent follows in this workspace.\n\n## Core rules\n\n- Answer first, in plain language.\n- Durable decisions go to the workspace, never to an agent's private memory.\n- Employer repos get a branch and a pull request, never a direct push.\n",
  "CLAUDE.md": "# CLAUDE.md\n\nRead AGENTS.md first. Claude adds nothing else here.\n",
  ".cursor/rules/workspace.mdc": "---\ndescription: Workspace rules for Cursor\nalwaysApply: true\n---\nRead AGENTS.md first.\n",
  "04-preferences/user-preferences.md": "# Preferences\n\n## Response style\n\nAnswer first. One idea per sentence. Expand jargon the first time.\n",
};

/** What the engine's `overview` command returns, for a browser with no engine behind it. */
export const sampleOverview: Overview & { issues: (Issue & { proposal?: Proposal })[] } = {
  workspace: "~/Projects/workspace",
  left: {},
  report: { seen: 1900, parsed: 0, unchanged: 1900, removed: 0, moved: [], millis: 195 },
  coverage: {
    files: 1900, typed: 1899, excluded: 1, unknown: 0,
    markdown_with_frontmatter: 1003, frontmatter_invalid: 1, edges: 2005, links: 4493, nested_repos: 1,
  },
  migrated: false,
  automatic: ["facts.drift", "facts.view-current", "frontmatter.portable", "batons.size", "batons.index"],
  not_for_agents: {
    "batons.size": "a baton's older history moves word for word, which the workspace app does; a rewrite could lose some",
    "links.resolve": "the right target is elsewhere in the workspace, which the agent doesn't see, so it could only delete the link",
    "tools.manifest-honesty": "the fix depends on what the tool does, which the agent doesn't see",
  },
  upkeep: {
    "batons.size": "Synapse moves older history to the baton's history folder by itself when nothing is lost; standing reference text goes to reference.md beside it",
    "batons.index": "Synapse writes the links to a baton's older history by itself",
    "coverage.accounted": "a layout rule or an exclude for the file, which ships in Synapse's next update; nothing in the workspace changes",
    "tools.manifest": "a manifest beside the script; it waits here until an agent that can read the script is handed it (Hand to an agent)",
    "tools.manifest-honesty": "the manifest's safety, corrected by an agent that can read the tool's source; it waits here until one is handed it (Hand to an agent)",
  },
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
      check: "skills.description-length", severity: "high", category: "description-length",
      nodes: ["03-skills/example-d/SKILL.md"], count: 1,
      summary: "The description is 1188 characters; the Agent Skills spec allows 1024.",
      fix: "Shorten it, moving routing detail into `metadata.triggers` (D53).", fix_kind: "edit",
    },
    {
      check: "skills.description-length", severity: "high", category: "description-length",
      nodes: ["03-skills/example-e/SKILL.md"], count: 1,
      summary: "The description is 1090 characters; the Agent Skills spec allows 1024.",
      fix: "Shorten it, moving routing detail into `metadata.triggers` (D53).", fix_kind: "edit",
    },
    {
      check: "facts.markers", severity: "medium", category: "facts",
      nodes: ["06-context/project-context.md"], count: 1,
      summary: "Line 12: a fact marker that doesn't close.",
      fix: "Fix the marker (model §7.1).", fix_kind: "edit",
    },
    {
      check: "links.resolve", severity: "high", category: "broken-link",
      nodes: ["06-context/memory/decision-3.md"], count: 1,
      summary: "A link to [[old-decision]] leads to no file.",
      fix: "Point it at the note it meant, or remove it.", fix_kind: "edit",
    },
    {
      check: "batons.size", severity: "low", category: "baton",
      nodes: ["07-projects/12-example/SESSION-STATE.md"], count: 1,
      summary: "The baton is 14 KB, over its 12 KB limit.",
      fix: "Move its older history to history/, word for word.", fix_kind: "edit",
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

/** A sample project's past: history, sessions and baton commits, as `project_timeline` answers. */
function samplePast(path: string) {
  const at = (d: string) => d;
  return {
    moments: [
      { date: at("2026-10-16T18:02:11-07:00"), title: "Baton: the screens on the service's API", body: "", agent: "Sample Person", kind: "commit", source: path, commit: "a1b2c3d", tier: "record" },
      { date: at("2026-10-16"), title: "Stage 2 items 5–14 built except the signing-dependent parts", body: "Conformance, every screen, the lock's engine, and the scorecard. Signing waits for an Apple team.", agent: null, kind: "history", source: path, commit: null, tier: "recent" },
      { date: at("2026-10-15"), title: "The service and its local API", body: "SessionID: s-15\nAgent: Claude\nSurface: Claude Code\nMachine: Sample Mac\nProject(s): 26-app\nSummary: The service runs from login, and the window talks to it over a socket only you can reach.", agent: "Claude · Claude Code · Sample Mac", kind: "session", source: "06-context/session-log.md", commit: null, tier: "recent" },
      { date: at("2026-10-14T09:00:00-07:00"), title: "26-app: project created", body: "", agent: "Sample Person", kind: "commit", source: path, commit: "0f0e0d0", tier: "record" },
      { date: at("2026-10-14"), title: "Project created", body: "A desktop app and tray service that makes the workspace visible and manageable.", agent: null, kind: "history", source: path, commit: null, tier: "recent" },
    ],
    notes: [
      { source: "06-context/project-context.md", section: "Active Projects", text: "**This app (2026-10-14, new):** A desktop workspace app with a tray service, for Mac and Windows." },
    ],
  };
}
