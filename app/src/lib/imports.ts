// Import as a new workspace (Stage 3 item 6): the service's imports, in the shapes it sends, and
// how each reads in words. The service does the work in the background; an `import` event says
// when one changed. No imports here, so `npm test` runs it directly.

export type ImportState = "preparing" | "ready" | "scanning" | "scanned" | "written" | "failed";

export type PassState = {
  pass: string;
  label: string;
  files: number;
  /** `waiting`, `running`, `complete`, `incomplete`, `failed` or `not-run`. */
  state: string;
  reason?: string;
  cost_usd?: number;
};

export type Estimate = { passes: number; files: number; tokens: number };

export type RuleCount = { check: string; severity: string; count: number };

export type Reach = {
  has_router: boolean;
  routed: number;
  described: number;
  applied: number;
  invoked: number;
  bundled: number;
  named: number;
  unreachable: string[];
};

export type ScanSummary = {
  scan: string;
  passes: number;
  passes_complete: string[];
  passes_incomplete: string[];
  assigned: number;
  covered: number;
  findings: number;
  retracted: number;
  agent_findings_raw: number;
  agent_findings_merged: number;
  by_source: Record<string, number>;
  by_severity: Record<string, number>;
  by_category: Record<string, number>;
  cost_usd: number;
  tokens: number;
  problems: string[];
  problem_count: number;
};

export type Gate = { metric: number; name: string; value: string; target: string; passed: boolean | null; examples?: string[]; note?: string };
export type Scorecard = { source: string; output: string; source_dialect: string; output_dialect: string; gates: Gate[] };

export type ImportInfo = {
  id: string;
  source: string;
  name: string;
  created: string;
  state: ImportState;
  error?: string;
  dialect?: { dialect: string; evidence: string[] };
  snapshot?: { path: string; files: number; markdown_files: number; links: number; commit: string | null; uncommitted_left_out: boolean; ignored_left_out?: number };
  inventory?: { files: number; typed: number; excluded: number; unknown: number; accounted: number; mapped: number; by_type: Record<string, number> };
  prepass?: {
    deep: number;
    inventory_only: number;
    reach: Reach;
    foundations_late: number;
    rule_findings: RuleCount[];
    baseline_requests: number;
    baseline_stable: boolean;
  };
  estimate?: Estimate;
  passes: PassState[];
  summary?: ScanSummary;
  gate?: string;
  written?: { dest: string; fixed: string[]; passed: boolean; scorecard: Scorecard };
  /** The fix-back branch in the original, once made (item 13). */
  fixback?: { branch: string; base: string; commit: string; files: string[]; left: number; pushed: false };
};

export type Evidence = { path: string; line?: number; quote: string };

export type Finding = {
  id: string;
  scan: string;
  category: string;
  severity: "critical" | "high" | "medium" | "low" | "info";
  confidence: "high" | "medium" | "low";
  nodes: string[];
  evidence?: Evidence[];
  summary: string;
  proposed_fix: string;
  fix_kind: string;
  source: "deterministic" | "agent";
  pass?: string;
  domain?: string;
};

export type Decision = { decision: "accept" | "edit" | "reject"; note?: string; at: string };

export type Area = { id?: string; title?: string; hub?: string; spokes?: string[]; notes?: string };

export type Findings = {
  findings: Finding[];
  retracted: (Finding & { retraction: { reason: string; pass: string } })[];
  synthesis: {
    domains: Record<string, { areas: Area[]; unassigned: string[]; merges: string[]; passes: string[] }>;
    spans_packets: string[];
    decisions: string[];
  } | null;
  summary: ScanSummary | null;
  review: Record<string, Decision>;
};

/** Each step of an import, and whether it's done, current or still to come. */
export type StepId = "snapshot" | "prepass" | "scan" | "review" | "write";
export type Step = { id: StepId; label: string; status: "done" | "current" | "later" | "failed" };

const LABELS: Record<StepId, string> = {
  snapshot: "Snapshot and inventory",
  prepass: "Pre-pass",
  scan: "Deep scan",
  review: "Review",
  write: "Write and score",
};

type S = Step["status"];
const BY_STATE: Record<Exclude<ImportState, "failed">, S[]> = {
  preparing: ["current", "later", "later", "later", "later"],
  ready: ["done", "done", "current", "later", "later"],
  scanning: ["done", "done", "current", "later", "later"],
  scanned: ["done", "done", "done", "current", "later"],
  written: ["done", "done", "done", "done", "done"],
};

export function steps(i: ImportInfo): Step[] {
  // A stopped import stopped while reading (no estimate yet) or while scanning.
  const statuses: S[] =
    i.state === "failed"
      ? i.estimate
        ? ["done", "done", "failed", "later", "later"]
        : ["failed", "later", "later", "later", "later"]
      : BY_STATE[i.state];
  return (Object.keys(LABELS) as StepId[]).map((id, n) => ({ id, label: LABELS[id], status: statuses[n] }));
}

/** A token count in words. */
export function tokens(n: number): string {
  // Large numbers as compact digits, never words (Sean, 2026-10-20): 427k, 5.8m, 1.4b.
  if (n >= 1_000) return `${compact(n)} tokens`;
  return `${n.toLocaleString()} tokens`;
}

export function dollars(n: number | undefined): string {
  return n === undefined ? "" : `$${n.toFixed(2)}`;
}

/** What a finding's review says, in a word. */
export function decisionOf(review: Record<string, Decision>, id: string): "waiting" | Decision["decision"] {
  return review[id]?.decision ?? "waiting";
}

export type ReviewFilter = "all" | "waiting" | "accept" | "edit" | "reject";

export function filterFindings(f: Finding[], review: Record<string, Decision>, filter: ReviewFilter): Finding[] {
  return filter === "all" ? f : f.filter((x) => decisionOf(review, x.id) === filter);
}

/** The scan's cost so far: passes that ended, and what they cost. */
export function progress(i: ImportInfo): { ended: number; total: number; cost: number } {
  const ended = i.passes.filter((p) => p.state !== "waiting" && p.state !== "running").length;
  return { ended, total: i.passes.length, cost: i.passes.reduce((s, p) => s + (p.cost_usd ?? 0), 0) };
}

/** The last part of a path, for a short label. */
export function folderName(path: string): string {
  return path.replace(/[\\/]+$/, "").split(/[\\/]/).pop() || path;
}

export const STATE_WORDS: Record<ImportState, string> = {
  preparing: "Reading",
  ready: "Ready to scan",
  scanning: "Scanning",
  scanned: "Ready to review",
  written: "Written",
  failed: "Stopped",
};

/** One write's scorecard, as Health → Create and import lists it. */
export type ScoreRow = { import: string; name: string; source: string; at: string; output: string; passed: number; failed: string[]; tracked: number };

/** Each row with the failed-gate count of the same source's write before it, newest first. */
export function withTrend(rows: ScoreRow[]): (ScoreRow & { before?: number })[] {
  const sorted = [...rows].sort((a, b) => b.at.localeCompare(a.at));
  return sorted.map((r, n) => {
    const prev = sorted.slice(n + 1).find((x) => x.source === r.source);
    return prev ? { ...r, before: prev.failed.length } : r;
  });
}

/** A large number as compact digits: 1.5k, 427k, 5.8m, 1.4b. Under 1,000 it's the number itself. */
export function compact(n: number): string {
  const step = (d: number, unit: string) => {
    const v = n / d;
    return `${v < 10 ? Number(v.toFixed(1)) : Math.round(v)}${unit}`;
  };
  if (n >= 1e9) return step(1e9, "b");
  if (n >= 1e6) return step(1e6, "m");
  if (n >= 1e3) return step(1e3, "k");
  return n.toLocaleString();
}
