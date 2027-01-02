import { type QueryClient, queryOptions } from "@tanstack/react-query";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Backlink } from "@/generated/Backlink";
import type { GrowthItem } from "@/generated/GrowthItem";
import type { MakeSkillView } from "@/generated/MakeSkillView";
import type { GrowthStep } from "@/generated/GrowthStep";
import type { Overrides } from "@/generated/Overrides";
import type { Connection } from "@/generated/Connection";
import type { Entry } from "@/generated/Entry";
import type { Field } from "@/generated/Field";
import type { Issue } from "@/generated/Issue";
import type { Opened } from "@/generated/Opened";
import type { Overview } from "@/generated/Overview";
import type { Past } from "@/generated/Past";
import type { Profile } from "@/generated/Profile";
import type { ProjectWork } from "@/generated/ProjectWork";
import type { ChecksReport } from "@/generated/ChecksReport";
import type { SessionRow } from "@/generated/SessionRow";
import type { WorkList } from "@/generated/WorkList";
import type { Project } from "@/generated/Project";
import type { Route } from "@/generated/Route";
import type { Run } from "@/generated/Run";
import type { Severity } from "@/generated/Severity";
import type { Skill } from "@/generated/Skill";
import type { Ticket } from "@/generated/Ticket";
import type { WebBase } from "@/generated/WebBase";
import { sampleApi, type Proposal } from "@/mock/data";
import type { McpServer, ToolInfo, ToolJob } from "@/lib/tools";
import type { Findings, ImportInfo, ScoreRow } from "@/lib/imports";
import { parseAppLink, type Target } from "@/lib/links";
import { toast } from "@unicron/ui";
import type { ChangeRecord } from "@/shared/review/model";

export type { Backlink, Connection, Entry, Field, Opened, Past, Profile, Project, ProjectWork, Run, SessionRow, Skill, Ticket, WorkList };
export type { WorkItem } from "@/generated/WorkItem";
export type { Ask } from "@/generated/Ask";
export type { Before } from "@/generated/Before";
export type { OrderEntry } from "@/generated/OrderEntry";
export type { RunAsk } from "@/generated/RunAsk";
export type { RefDoc } from "@/generated/RefDoc";
export type { DecisionDraft } from "@/generated/DecisionDraft";
export type { Asks } from "@/generated/Asks";
export type { CopyReport } from "@/generated/CopyReport";
export type { SyncReport } from "@/generated/SyncReport";
export type { Moment } from "@/generated/Moment";
export type { Note } from "@/generated/Note";

/**
 * The interface's one door to the engine (D81, D85). Inside the app, every read is a Tauri command
 * backed by the Rust crates. Opened in a plain browser (`npm run dev`), there's no engine, so the
 * same shapes come from sample data and the screen says so.
 */
export const IN_APP = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export type Source = "engine" | "sample";

/**
 * An issue as Health lists it: what the checks found, plus a stable id for the address bar.
 * Agent proposals (D84) arrive with agent jobs; until then only the sample data carries one.
 */
export type HealthIssue = Issue & { id: string; proposal?: Proposal };

export type OverviewData = Omit<Overview, "issues"> & { issues: HealthIssue[]; source: Source };

/** The checks already sort issues, most severe first. This adds ids: check and first file, numbered when they repeat. */
function withIds(o: Overview & { issues: (Issue & { proposal?: Proposal })[] }, source: Source): OverviewData {
  const seen = new Map<string, number>();
  const issues = o.issues.map((i) => {
    const base = `${i.check}:${i.nodes[0] ?? ""}`;
    const n = seen.get(base) ?? 0;
    seen.set(base, n + 1);
    return { ...i, id: n ? `${base}:${n}` : base };
  });
  return { ...o, issues, source };
}

/**
 * One call to the service's local API (D96), through the app's allow-listed `api` command. In a
 * plain browser the same call answers from sample data.
 */
export async function api<T>(method: string, params: unknown = null): Promise<T> {
  if (!IN_APP) return sampleApi(method, params) as T;
  return invoke<T>("api", { method, params });
}

export const SOURCE: Source = IN_APP ? "engine" : "sample";

/**
 * A call that only the browser's sample data answers: screens whose real data comes with Stage 4
 * read it this way, so the app's allow-list (T2) never has to name a method the service lacks.
 */
export async function sampleOnly<T>(method: string, params: unknown = null): Promise<T> {
  if (IN_APP) throw new Error(`"${method}" is sample data only; the service has no such method`);
  return sampleApi(method, params) as T;
}

export async function fetchOverview(): Promise<OverviewData> {
  return withIds(await api<Overview>("overview"), SOURCE);
}

/**
 * The service keeps the index current and pushes what changed (D91, D96), so the screens refresh on
 * its events. The 30 s staleness is only a fallback.
 */
export const overviewQuery = queryOptions({ queryKey: ["overview"], queryFn: fetchOverview, staleTime: 30_000 });

/** The workspace's tools, and Health's runs of them (item 7). A run's end arrives as a `tool` event. */
export const toolsQuery = queryOptions({ queryKey: ["tools"], queryFn: () => api<ToolInfo[]>("tools"), staleTime: 60_000 });
export const mcpServersQuery = queryOptions({ queryKey: ["mcp_servers"], queryFn: () => api<McpServer[]>("mcp_servers"), staleTime: 60_000 });
export const toolJobsQuery = queryOptions({ queryKey: ["tool_jobs"], queryFn: () => api<ToolJob[]>("tool_jobs") });

/** Which issues a run of agent fixes covers: checks, files, or all (F22). */
export type FixScope = { checks?: string[]; paths?: string[] };
/** One file an agent was asked to fix, and how it went. */
export type AgentFixed = { path: string; state: "drafted" | "refused" | "failed" | "not-run"; reason?: string; note?: string; cost_usd?: number };
/** What a run would do and cost: the files and issues asked about, and the ones left out. */
export type AgentFixEstimate = {
  files: number; issues: number; tokens: number;
  /** Each issue's `change` is what fixing it changes, in a plain sentence; older services send none. */
  asks: { path: string; issues: { check: string; summary: string; fix: string; change?: string }[] }[];
  left_out: { path: string; check: string; why: string }[];
};
/** One run of agent fixes. */
export type AgentFixJob = {
  id: string; started: string;
  /** D192: `stopping` (asked to stop; the files being drafted finish), `stopped`, and
   * `interrupted` (the app stopped mid-run; what was drafted is kept as a proposal). */
  state: "running" | "stopping" | "done" | "stopped" | "interrupted" | "failed";
  files: number; tokens: number;
  results: AgentFixed[]; drafted: number; cost_usd: number; proposal: SavedProposal | null; error: string | null;
  /** A bulk fix: made and committed when it ends, and the commit it made. */
  apply?: boolean; commit?: string | null;
  /** The files being drafted right now (D192). */
  in_progress?: string[];
  /** A bulk fix whose files were written but whose commit was refused: Commit again (D192). */
  commit_failed?: boolean;
};
export const agentFixEstimateQuery = (scope: FixScope) =>
  queryOptions({ queryKey: ["agent_fix_estimate", scope], queryFn: () => api<AgentFixEstimate>("agent_fix_estimate", scope), staleTime: 30_000 });
export const agentFixJobsQuery = queryOptions({
  queryKey: ["agent_fix_jobs"],
  queryFn: () => api<AgentFixJob[]>("agent_fix_jobs"),
  // While a run is going, ask each second too: each file's event normally refreshes this, and a
  // missed one shouldn't leave the progress standing still (D192).
  refetchInterval: (q) => (q.state.data?.some((j) => j.state === "running" || j.state === "stopping") ? 1000 : false),
});

/** Imports (Stage 3 item 6). Each change to one arrives as an `import` event. */
export const importsQuery = queryOptions({ queryKey: ["imports"], queryFn: () => api<ImportInfo[]>("imports"), staleTime: 10_000 });
export const importScoresQuery = queryOptions({ queryKey: ["import_scores"], queryFn: () => api<ScoreRow[]>("import_scores"), staleTime: 30_000 });
export const importFindingsQuery = (id: string) =>
  queryOptions({ queryKey: ["import_findings", id], queryFn: () => api<Findings>("import_findings", { id }), staleTime: 30_000 });

/** A saved proposal, as the service lists it; `diff` when one is asked for. */
export type SavedProposal = {
  id: string;
  title: string;
  why: string;
  created: string;
  state: "proposed" | "applied" | "undone" | "dismissed" | "superseded";
  files: string[];
  written: string[];
  diff?: string;
  /** What a reviewer needs beside the diff, or why nothing (plan 12, D136); with `diff`. */
  context?: ReviewContext;
  /** The review context it was proposed with (Stage L L1.5). */
  proposed_with?: ReviewContext;
  /** The agent that asked for it, and its own words; absent for a change the app drafted itself. */
  asked?: { by?: string; title?: string; why?: string };
  /** The change evaluator's record: guess, test, window and origin; the ledger row's id once applied (L1.5, SY-04). */
  record?: ChangeRecord;
};

/** Review context: whether the change needs any, why, and the parts that bear on it. */
export type ReviewContext = { needed: boolean; reason: string; parts: { title: string; items: string[] }[] };

/** The load simulator's answer: the route, each loaded file's token estimate, and the total. */
export type Simulation = { route: Route; files: { path: string; tokens: number }[]; tokens: number; estimator: string };

/** A project's past (F9): its timeline, newest first, and what the shared context files say. */
export const pastQuery = (path: string) =>
  queryOptions({ queryKey: ["past", path], queryFn: () => api<Past>("project_timeline", { path }), staleTime: 30_000 });
/** What a project points at outside the workspace: repositories, trackers, tickets, checkouts. */
export const connectionsQuery = (path: string) =>
  queryOptions({ queryKey: ["connections", path], queryFn: () => api<Connection[]>("project_connections", { path }), staleTime: 60_000 });
/** The tracker that leads a project's work, and what would collide in its checkouts (plan 13, W0). */
export const workQuery = (path: string) =>
  queryOptions({ queryKey: ["work", path], queryFn: () => api<ProjectWork>("project_work", { path }), staleTime: 30_000 });
/** Every project's organising checks with its asks beside them (L3.6, L3.9; SY-33). */
export const projectChecksQuery = () =>
  queryOptions({ queryKey: ["project_checks"], queryFn: () => api<ChecksReport>("project_checks"), staleTime: 30_000 });
/** A repository's open issues as the work list (plan 13, W2), through your own gh, only when asked. */
export const worklistQuery = (repo: string) =>
  queryOptions({ queryKey: ["worklist", repo], queryFn: () => api<WorkList>("project_worklist", { repo }), staleTime: 60_000 });
/** A GitHub repository's open issues and pull requests, through your own gh (only when asked). */
export const ticketsQuery = (repo: string) =>
  queryOptions({ queryKey: ["tickets", repo], queryFn: () => api<Ticket[]>("project_tickets", { repo }), staleTime: 60_000 });
/** Opens a web address in your browser (http and https only). */
export const openUrl = (url: string) => api<boolean>("open_url", { url });

/** You, as this device knows you (F6): personal use has no account. */
export const profileQuery = queryOptions({ queryKey: ["profile"], queryFn: () => api<Profile>("profile"), staleTime: Infinity });
export const projectsQuery = queryOptions({ queryKey: ["projects"], queryFn: () => api<Project[]>("projects"), staleTime: 30_000 });
export const skillsQuery = queryOptions({ queryKey: ["skills"], queryFn: () => api<Skill[]>("skills"), staleTime: 60_000 });
/** Sean's gate overrides from the workspace's signed ledger, and this device's receipts of them (History). */
export const overridesQuery = queryOptions({ queryKey: ["overrides"], queryFn: () => api<Overrides>("overrides"), staleTime: 30_000 });
export const historyQuery = queryOptions({ queryKey: ["history"], queryFn: () => api<Run[]>("history", { limit: 60 }), staleTime: 30_000 });
export const proposalsQuery = queryOptions({ queryKey: ["proposals"], queryFn: () => api<SavedProposal[]>("proposals"), staleTime: 30_000 });
/** A change whose window closed and whose follow-up can't be proposed, with why (L7.1). */
export type GrowthPending = { change: string; verdict: string; step: GrowthStep; title: string | null; blocked: string | null };
/** The growth loop (L7.1, SY-52): each proposal's place in it (to review, on trial, archived). */
export type Growth = { items: GrowthItem[]; pending: GrowthPending[] };
export const growthQuery = queryOptions({ queryKey: ["growth"], queryFn: () => api<Growth>("growth"), staleTime: 30_000 });
/** "Make this a skill" (L7.3, SY-52): repeated steps from this machine's hub, each with its draft once drafted. */
export const makeSkillQuery = queryOptions({ queryKey: ["make_skill"], queryFn: () => api<MakeSkillView>("make_skill"), staleTime: 30_000 });
export const proposalQuery = (id: string) =>
  queryOptions({ queryKey: ["proposal", id], queryFn: () => api<SavedProposal>("proposal", { id }) });
export const simulateQuery = (request: string) =>
  queryOptions({ queryKey: ["simulate", request], queryFn: () => api<Simulation>("simulate", { request }), staleTime: 60_000 });

/** A file for the Library's editor: its text, or why it's read-only; its node, issues and form. */
export type FileAnswer = {
  file: Opened | null;
  readonly: string | null;
  node: { type: string | null; id: string | null; title: string | null; class: string; frontmatter: Record<string, unknown> | null; fm_error: string | null } | null;
  issues: Issue[];
  form: Field[] | null;
};

/** A fact's impact review: its home, the slots that copy it, the views that show it, and mentions. */
export type Impact = {
  fact: string;
  home: { path: string; home: string; value: string };
  slots: [string, number, string, boolean][];
  views: [string, number, string][];
  mentions: [string, number][];
  /** Mentions in history (session logs, archives, decisions, `## History`, pinned), left alone. */
  history: [string, number][];
};

export const filesQuery = queryOptions({ queryKey: ["files"], queryFn: () => api<Entry[]>("files"), staleTime: 30_000 });
export const fileQuery = (path: string) =>
  queryOptions({ queryKey: ["file", path], queryFn: () => api<FileAnswer>("file", { path }), staleTime: Infinity });
export const backlinksQuery = (path: string) =>
  queryOptions({ queryKey: ["backlinks", path], queryFn: () => api<Backlink[]>("backlinks", { path }), staleTime: 30_000 });

/** One line of a unified diff, for the diff view. */
export type DiffLine = { kind: "file" | "hunk" | "context" | "add" | "remove"; text: string };

export function parseDiff(diff: string): DiffLine[] {
  return diff
    .split("\n")
    .filter((l) => l !== "" && !l.startsWith("--- "))
    .map((l): DiffLine => {
      if (l.startsWith("+++ ")) return { kind: "file", text: l.slice(4).replace(/^b\//, "") };
      if (l.startsWith("@@")) return { kind: "hunk", text: l };
      if (l.startsWith("+")) return { kind: "add", text: l.slice(1) };
      if (l.startsWith("-")) return { kind: "remove", text: l.slice(1) };
      return { kind: "context", text: l.slice(1) };
    });
}

/** Where the workspace's files open on the web (D107's phone links): GitHub at the default branch, or null. */
export const webBaseQuery = queryOptions({ queryKey: ["web_base"], queryFn: () => api<WebBase | null>("web_base"), staleTime: Infinity });

/**
 * Links that open the app (D107). The app keeps the newest one and says one is waiting
 * (`sy:open`); the page takes it and goes there. A link this app doesn't open says so and stays
 * where you are. Inside the app only.
 */
export function followLinks(go: (target: Target) => Promise<void>): void {
  if (!IN_APP) return;
  const take = async () => {
    const raw = await invoke<string | null>("take_link");
    if (!raw) return;
    const target = parseAppLink(raw);
    if (!target) {
      toast.error("That link isn't one this app opens.");
      return;
    }
    await go(target);
  };
  void take();
  void listen("sy:open", () => void take());
}

/** Refreshes the screens when the service reports what changed. Inside the app only. */
export function followEngine(queries: QueryClient): void {
  if (!IN_APP) return;
  void listen<{ kind: string }>("sy:event", (e) => {
    const kind = e.payload.kind;
    if (kind === "change" || kind === "status") {
      for (const key of ["overview", "projects", "skills", "history", "files", "file", "backlinks", "agent_fix_estimate"]) void queries.invalidateQueries({ queryKey: [key] });
    }
    if (kind === "proposal" || kind === "applied" || kind === "contested" || kind === "change") void queries.invalidateQueries({ queryKey: ["proposals"] });
    if (kind === "proposal" || kind === "applied" || kind === "change") void queries.invalidateQueries({ queryKey: ["growth"] });
    // A tool run ended: its result, and its issues in Health's list.
    if (kind === "tool") for (const key of ["tool_jobs", "overview"]) void queries.invalidateQueries({ queryKey: [key] });
    if (kind === "change") void queries.invalidateQueries({ queryKey: ["tools"] });
    // A run of agent fixes ended: its result, what's left to estimate, and its proposal.
    if (kind === "agent_fix") for (const key of ["agent_fix_jobs", "agent_fix_estimate", "proposals"]) void queries.invalidateQueries({ queryKey: [key] });
    // An import moved on: its step, and once scanned, its findings.
    if (kind === "import") for (const key of ["imports", "import_findings", "import_scores"]) void queries.invalidateQueries({ queryKey: [key] });
    // The scheduled lint found something, or the weekly digest went out (L7.2).
    if (kind === "finding" || kind === "digest" || kind === "status") for (const key of ["findings", "digest"]) void queries.invalidateQueries({ queryKey: [key] });
    // The listener found something, or a change (an applied sources proposal) moved the lock (L2.9).
    if (kind === "listener" || kind === "applied" || kind === "change") void queries.invalidateQueries({ queryKey: ["sources"] });
  });
}

export function severityCounts(issues: HealthIssue[]): Record<Severity, number> {
  const counts = { critical: 0, high: 0, medium: 0, low: 0, info: 0 };
  for (const i of issues) counts[i.severity] += 1;
  return counts;
}

/** Where an issue is: one file (and its line, when the check reads line by line), or the first of several. */
export function issuePlace(i: Issue): string {
  const first = i.nodes[0] ?? "";
  return i.count > 1 ? `${first} and ${(i.count - 1).toLocaleString()} more` : i.line ? `${first}, line ${i.line.toLocaleString()}` : first;
}
