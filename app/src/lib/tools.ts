// Health's workspace tools (Stage 2 item 7): which of the workspace's tools Health offers, and how
// a run reads in words. The service runs them through the tool runner, in the background.

export type ToolSafety = "read-only" | "writes-workspace" | "writes-outside";

export type ToolRunInfo = { name: string; description: string | null; safety: ToolSafety; network: boolean; timeout_s: number };

export type ToolInfo = { name: string; description: string | null; entry: string; runs: ToolRunInfo[] };

/** One MCP server the workspace's agent settings name (`.mcp.json`, `.cursor/mcp.json`, `.claude/settings.json`). */
export type McpServer = { name: string; file: string; detail: string; remote: boolean };

/** A workspace tool's runs as what they can do: "Writes", "Network", or "Read-only". */
export function canWords(runs: ToolRunInfo[]): string[] {
  const writes = runs.some((r) => r.safety !== "read-only");
  const network = runs.some((r) => r.network);
  return [writes ? "Writes" : "Read-only", ...(network ? ["Network"] : [])];
}

/** One issue a failed run raised, as the checks write them. */
export type RunIssue = { check: string; severity: string; summary: string; fix: string; nodes: string[] };

export type ToolJob = {
  id: string;
  tool: string;
  run: string;
  started: string;
  state: "running" | "done";
  safety: ToolSafety;
  network: boolean;
  timeout_s: number;
  passed: boolean | null;
  exit_code: number | null;
  timed_out: boolean;
  millis: number | null;
  stdout: string;
  stderr: string;
  issues: RunIssue[];
};

/** What Health offers, in this order, when the workspace has the tool and the run. */
export type HealthTool = { tool: string; run: string; label: string; does: string };

export const HEALTH_TOOLS: HealthTool[] = [
  { tool: "workspace-doctor", run: "check", label: "Doctor", does: "Checks this machine's workspace setup: hooks, the pinned library, identities and installs. Reports only." },
  { tool: "workspace-harness", run: "full", label: "Harness", does: "Every gate in order: quality, connections and token budgets. Takes several minutes." },
  { tool: "nightly", run: "check", label: "Generated files", does: "Asks each generator whether its files are out of date. Writes nothing." },
  { tool: "nightly", run: "rebuild", label: "Rebuild generated files", does: "Rebuilds the registry, related blocks, trigger routes and history indexes, and lists what it wrote." },
];

export type Offered = HealthTool & { info: ToolRunInfo };

/** The Health tools this workspace has, each with its run's safety and limits. */
export function offered(tools: ToolInfo[], list: HealthTool[] = HEALTH_TOOLS): Offered[] {
  return list.flatMap((h) => {
    const info = tools.find((t) => t.name === h.tool)?.runs.find((r) => r.name === h.run);
    return info ? [{ ...h, info }] : [];
  });
}

/** The newest run of a tool's run, if any. Jobs come newest first. */
export function lastRun(jobs: ToolJob[], tool: string, run: string): ToolJob | undefined {
  return jobs.find((j) => j.tool === tool && j.run === run);
}

/** A tool runs one run at a time, so every run of a tool waits while one is going. */
export function busy(jobs: ToolJob[], tool: string): boolean {
  return jobs.some((j) => j.tool === tool && j.state === "running");
}

function seconds(ms: number): string {
  return ms < 10_000 ? `${(ms / 1000).toFixed(1)} s` : ms < 120_000 ? `${Math.round(ms / 1000)} s` : `${Math.round(ms / 60_000)} min`;
}

/** A run's outcome in a few words. */
export function outcome(j: ToolJob): string {
  if (j.state === "running") return "Running…";
  const took = j.millis === null ? "" : ` in ${seconds(j.millis)}`;
  if (j.passed) return `Passed${took}`;
  if (j.timed_out) return `Stopped at its ${j.timeout_s} s limit`;
  if (j.exit_code !== null) return `Failed (exit ${j.exit_code})${took}`;
  return "Couldn't run";
}

/** What a run that changes files says before it starts; read-only runs need no question. */
export function confirmText(o: Offered): string | null {
  if (o.info.safety === "read-only") return null;
  return o.info.safety === "writes-workspace"
    ? "This writes files in your workspace directly, not as a proposal to review. Git keeps the versions it replaces."
    : "This writes files outside your workspace, on this computer.";
}
