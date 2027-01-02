// The thin hooks over the shared data: each reads what the app already loads and hands it to its
// pure function (nav-counts.ts, needs-you.ts, live.ts, activity.ts), where the rules and their
// tests are.
import { useQuery } from "@tanstack/react-query";
import { useWorkspaces } from "@/components/settings/store";
import { approvalsQuery } from "@/lib/approvals";
import { workspaceName } from "@/lib/connections";
import { agentFixJobsQuery, historyQuery, importsQuery, overridesQuery, overviewQuery, projectsQuery, proposalsQuery, skillsQuery, toolJobsQuery } from "@/lib/engine";
import { updateBadge, updateStatusQuery } from "@/lib/updates";
import { activity, type ActivityFilter } from "@/shared/activity";
import { live, type Live } from "@/shared/live";
import { agentAsks, ownDrafts } from "@/shared/agent-asks";
import { navCounts, type NavCounts } from "@/shared/nav-counts";
import { useRemedyContext } from "@/components/Remedies";
import { chipCounts, listOf, sectionsOf } from "@/places/checks/model";
import { needsYou, type NeedsYou, type Own, type TimedNeed } from "@/shared/needs-you";
import { agentAppsQuery, coordSessionsQuery, harnessesQuery, setupQuery } from "@/shared/queries";

/** The sidebar's counts, the rail's marks, the agent apps found, and the update mark (Y-01). */
export function useNavCounts(): NavCounts {
  const overview = useQuery(overviewQuery);
  const skills = useQuery(skillsQuery);
  const harnesses = useQuery(harnessesQuery);
  const projects = useQuery(projectsQuery);
  const agents = useQuery(agentAppsQuery);
  const imports = useQuery(importsQuery);
  const update = useQuery(updateStatusQuery);
  const proposals = useQuery(proposalsQuery);
  const setup = useQuery(setupQuery);
  // The same sections the Checks list draws, so its Failing chip and this item agree.
  const remedies = useRemedyContext();
  const checks = { data: remedies.overview.data, hints: remedies.hints, ctx: remedies.ctx };
  const sections = checks.data ? sectionsOf(checks.data.issues, checks.hints, checks.ctx) : undefined;
  return navCounts({
    // A failed read shows no counts, even when an older answer is still held.
    overview: overview.isError ? undefined : overview.data,
    skills: skills.data,
    harnesses: harnesses.data,
    projects: projects.data,
    agents: agents.data,
    imports: imports.data,
    update: updateBadge(update.data),
    proposals: proposals.data,
    setup: setup.data?.requests,
    failing: sections && chipCounts(sections).failing,
    choices: sections && listOf(sections, "failing").filter((r) => r.remedy === "decision").length,
  });
}

/** What waits on you, first by Y-04's priority. `own` is what the place on screen already lists. */
export function useNeedsYou(own?: Own): NeedsYou {
  const calls = useQuery(approvalsQuery);
  const proposals = useQuery(proposalsQuery);
  const harnesses = useQuery(harnessesQuery);
  const setup = useQuery(setupQuery);
  const sessions = useQuery(coordSessionsQuery);
  return needsYou({
    calls: calls.data?.waiting,
    pauses: sessions.data?.paused,
    proposals: proposals.data,
    harnessChanges: harnesses.data?.proposals,
    setup: setup.data?.requests,
    runs: harnesses.data?.runs,
  }, own);
}

/** What agents ask that can wait, newest first; every request's key, answered ones too; and the read behind them. */
export function useAgentAsks() {
  const proposals = useQuery(proposalsQuery);
  const setup = useQuery(setupQuery);
  const harnesses = useQuery(harnessesQuery);
  const runs = harnesses.data?.runs;
  return {
    asks: agentAsks({ proposals: proposals.data, setup: setup.data?.requests, runs }),
    all: new Set([
      ...(proposals.data ?? []).map((p) => `change:${p.id}`),
      ...(setup.data?.requests ?? []).map((r) => `setup:${r.id}`),
      ...(runs ?? []).map((r) => `run:${r.run}`),
    ]),
    // The changes are the list; a setup or a run that can't be read only leaves its own rows out.
    read: {
      isPending: proposals.isPending || setup.isPending || harnesses.isPending,
      isError: proposals.isError,
      error: proposals.error,
      data: setup.isPending || harnesses.isPending ? undefined : proposals.data,
      refetch: () => Promise.all([proposals.refetch(), setup.refetch(), harnesses.refetch()]),
    },
  };
}

/** What the app itself needs from you, for the Overview: what runs out, its drafts, and the checks with a choice to make. */
export function useOwnNeeds() {
  const { overview, hints, ctx } = useRemedyContext();
  const proposals = useQuery(proposalsQuery);
  const needs = useNeedsYou();
  return {
    timed: [needs.first, ...needs.rest].filter((n): n is TimedNeed => n?.kind === "call" || n?.kind === "pause"),
    drafts: ownDrafts(proposals.data),
    choices: overview.data ? listOf(sectionsOf(overview.data.issues, hints, ctx), "failing").filter((r) => r.remedy === "decision") : [],
  };
}

/** What is running now, the one to show first. */
export function useLive(): Live[] {
  const fixes = useQuery(agentFixJobsQuery);
  const imports = useQuery(importsQuery);
  const tools = useQuery(toolJobsQuery);
  const overview = useQuery(overviewQuery);
  const workspaces = useWorkspaces();
  // The workspace's name while it is read, as the switcher names it: the open one in the list,
  // else the overview's folder, else none (the item then says "Checking" alone).
  const open = workspaces.data?.find((w) => w.open)?.name;
  return live({
    fixes: fixes.data,
    imports: imports.data,
    tools: tools.data,
    reading: overview.isFetching ? { workspace: open ?? (overview.data ? workspaceName(overview.data.workspace) : undefined) } : null,
  });
}

/** History's one list, newest first; `filter` narrows it to a chip's kind. */
export function useActivity(filter?: ActivityFilter) {
  const overrides = useQuery(overridesQuery);
  const fixes = useQuery(agentFixJobsQuery);
  const tools = useQuery(toolJobsQuery);
  const checks = useQuery(historyQuery);
  return {
    rows: activity({ overrides: overrides.data?.overrides, fixes: fixes.data, tools: tools.data, checks: checks.data }, filter),
    /** True until all four lists have answered once. */
    reading: overrides.isPending || fixes.isPending || tools.isPending || checks.isPending,
    /** The first list that couldn't be read, in the service's words. */
    error: overrides.error ?? fixes.error ?? tools.error ?? checks.error,
  };
}
