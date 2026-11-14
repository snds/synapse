import { useId, useState } from "react";
import { CopyBlock } from "@/components/CopyBlock";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Button, Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, Empty, EmptyDescription, EmptyHeader,
  EmptyMedia, EmptyTitle, Icon, Spinner, Tabs, TabsList, TabsTrigger, ToggleGroup, ToggleGroupItem, type IconName, cn,
} from "@unicron/ui";
import { Link, useNavigate, useSearch } from "@tanstack/react-router";
import { toast } from "@unicron/ui";
import { DetailSheet, Fact, SheetSection } from "@/components/DetailSheet";
import { IssueDetails, ProposalDetails } from "@/components/Inspector";
import { DecisionsSheet } from "@/components/InPlace";
import { Page, PaneBar, SampleTag } from "@/components/Page";
import { RunBadge, SEVERITIES, SeverityIcon, type RunState } from "@/components/Status";
import { HealthRow } from "@/components/HealthRow";
import { AgentFix, AgentFixStatus, DraftAutomatic, FixMark, TONE_BAND, TONE_INK, useFixProgress, useRemedyContext } from "@/components/Remedies";
import { api, historyQuery, importScoresQuery, issuePlace, overviewQuery, proposalsQuery, severityCounts, toolJobsQuery, toolsQuery, type HealthIssue, type Run } from "@/lib/engine";
import { byRemedy, counted, forYou, groupTitle, REMEDY, type CheckGroup, type Remedy } from "@/lib/remedy";
import { plain } from "@/lib/rich";
import { withTrend } from "@/lib/imports";
import { ago } from "@/lib/resume";
import { busy, confirmText, HEALTH_TOOLS, lastRun, offered, outcome, type Offered, type ToolJob } from "@/lib/tools";
import type { Severity } from "@/mock/data";

/**
 * Critical and high issues over the last runs, oldest to newest, as a small line. The same
 * numbers are in its label, so it never rests on the picture alone.
 */
function Trend({ runs }: { runs: Run[] }) {
  const points = [...runs].reverse().map((r) => r.critical + r.high);
  if (points.length < 2) return null;
  const max = Math.max(...points, 1);
  const w = 120, h = 24;
  const xy = points.map((v, i) => `${((i / (points.length - 1)) * w).toFixed(1)},${(h - (v / max) * (h - 2) - 1).toFixed(1)}`);
  const label = `Critical and high issues over the last ${counted(points.length, "run")}: from ${points[0]} to ${points[points.length - 1]}`;
  return (
    <span className="flex items-center gap-2 text-xs text-muted-foreground" title={label}>
      <svg width={w} height={h} viewBox={`0 0 ${w} ${h}`} role="img" aria-label={label} className="text-warning-text">
        <polyline points={xy.join(" ")} fill="none" stroke="currentColor" strokeWidth="1.5" />
      </svg>
      <span aria-hidden className="tabular-nums">{points[points.length - 1]}</span>
    </span>
  );
}

/** Proposals: waiting ones first, then what was applied, undone, rejected or replaced. */
function Fixes({ selected, onSelect }: { selected?: string; onSelect: (id: string) => void }) {
  const proposals = useQuery(proposalsQuery);
  const order = { proposed: 0, applied: 1, undone: 2, dismissed: 3, superseded: 4 };
  const list = [...(proposals.data ?? [])].sort((a, b) => order[a.state] - order[b.state] || b.id.localeCompare(a.id));
  if (proposals.isPending) return <Notice icon="hourglass" title="Reading the proposals…" />;
  if (list.length === 0)
    return (
      <Notice icon="checkmark--outline" title="No fixes waiting">
        <EmptyDescription>When a changed file has a mechanical fix, it appears here as a diff to accept or reject.</EmptyDescription>
      </Notice>
    );
  return (
    <ul className="min-h-0 flex-1 divide-y overflow-y-auto" aria-label="Fixes">
      {list.map((p) => (
        <li key={p.id}>
          <button
            type="button"
            aria-current={selected === p.id ? "true" : undefined}
            onClick={() => onSelect(p.id)}
            className={cn(
              "grid w-full grid-cols-[96px_minmax(0,1fr)] items-center gap-3 px-6 py-3 text-left outline-none focus-visible:bg-accent",
              selected === p.id ? "bg-primary-soft text-foreground edge-l" : "hover:bg-state-hover",
            )}
          >
            <span className="text-xs font-medium capitalize">{p.state === "proposed" ? "Waiting" : p.state === "superseded" ? "Replaced" : p.state}</span>
            <span className="min-w-0">
              <span className="block truncate text-sm font-medium">{p.title}</span>
              <span className="block truncate font-mono type-meta text-muted-foreground">{p.files.join(", ")}</span>
            </span>
          </button>
        </li>
      ))}
    </ul>
  );
}

const stateOf = (j?: ToolJob): RunState => (!j ? "never" : j.state === "running" ? "running" : j.passed ? "passed" : "failed");

/**
 * Health's workspace tools (item 7): doctor, the harness and the nightly rebuild, when the
 * workspace has them. Each shows its last run; Run starts one in the background, and a run that
 * writes asks first. A failed run's issues join the Issues tab.
 */
function Tools({ selected, onSelect }: { selected?: string; onSelect: (id: string) => void }) {
  const tools = useQuery(toolsQuery);
  const jobs = useQuery(toolJobsQuery);
  const queries = useQueryClient();
  const [asking, setAsking] = useState<Offered | null>(null);
  const start = useMutation({
    mutationFn: ({ o, allow }: { o: Offered; allow: boolean }) => api<ToolJob>("tool_run", { tool: o.tool, run: o.run, allow_write: allow }),
    onSuccess: (job, { o }) => {
      void queries.invalidateQueries({ queryKey: ["tool_jobs"] });
      toast(job.state === "running" ? `${o.label} is running. Its result appears here when it ends.` : `${o.label}: ${outcome(job)}`);
    },
    onError: (e, { o }) => toast.error(`${o.label} didn't start: ${String(e)}`),
  });
  const list = offered(tools.data ?? []);
  const all = jobs.data ?? [];
  if (tools.isPending) return <Notice icon="hourglass" title="Reading the workspace's tools…" />;
  if (tools.isError)
    return (
      <Notice icon="warning" title="Couldn't read the workspace's tools">
        <EmptyDescription>{String(tools.error)}</EmptyDescription>
      </Notice>
    );
  if (list.length === 0)
    return (
      <Notice icon="tools" title="No workspace tools to run">
        <EmptyDescription>Health runs doctor, the harness and the nightly rebuild once the workspace has a tool.json for each.</EmptyDescription>
      </Notice>
    );
  return (
    <>
      <ul className="min-h-0 flex-1 divide-y overflow-y-auto" aria-label="Workspace tools">
        {list.map((o) => {
          const last = lastRun(all, o.tool, o.run);
          const going = busy(all, o.tool);
          const writes = o.info.safety !== "read-only";
          const current = !!last && selected === last.id;
          return (
            <li key={`${o.tool} ${o.run}`} className={cn("flex items-center gap-3 pr-6", current ? "bg-primary-soft text-foreground edge-l" : "")}>
              <button
                type="button"
                disabled={!last}
                aria-current={current ? "true" : undefined}
                onClick={() => last && onSelect(last.id)}
                className={cn(
                  "grid min-w-0 flex-1 grid-cols-[96px_minmax(0,1fr)] items-center gap-3 py-3 pl-6 text-left outline-none focus-visible:bg-accent",
                  last && !current && "hover:bg-state-hover",
                )}
              >
                <RunBadge state={stateOf(last)} className="justify-self-start" />
                <span className="min-w-0">
                  <span className="block truncate text-sm font-medium">{o.label}</span>
                  <span className="block truncate text-xs text-muted-foreground">{o.does}</span>
                  <span className="block truncate font-mono type-meta text-muted-foreground">
                    {o.tool} {o.run} · {last ? `${outcome(last)} · ${ago(last.started)}` : "not run yet"}
                    {o.info.network && " · uses the network"}
                    {writes && " · writes files"}
                  </span>
                </span>
              </button>
              <Button
                variant="outline"
                aria-label={`${going ? "Running" : "Run"} ${o.label}`}
                disabled={going || start.isPending}
                onClick={() => (writes ? setAsking(o) : start.mutate({ o, allow: false }))}
              >
                {going ? <Spinner /> : <Icon name={writes ? "tools" : "play"} />}
                {going ? "Running" : "Run"}
              </Button>
            </li>
          );
        })}
      </ul>
      <Dialog open={!!asking} onOpenChange={(open) => !open && setAsking(null)} closeOnOutsideClick={false}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{asking?.label}?</DialogTitle>
            <DialogDescription>{asking ? `${asking.does} ${confirmText(asking) ?? ""}` : ""}</DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="outline" onClick={() => setAsking(null)}>Cancel</Button>
            <Button
              onClick={() => {
                if (asking) start.mutate({ o: asking, allow: true });
                setAsking(null);
              }}
            >
              <Icon name="tools" /> {asking?.label}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  );
}

/**
 * Create and import (Stage 3 item 7): every write's scorecard, newest first, each beside the
 * failed-gate count of its source's write before it. A row opens its import.
 */
function Scores() {
  const scores = useQuery(importScoresQuery);
  const rows = withTrend(scores.data ?? []);
  if (scores.isPending) return <Notice icon="hourglass" title="Reading the scorecards…" />;
  if (scores.isError)
    return (
      <Notice icon="warning" title="Couldn't read the scorecards">
        <EmptyDescription>{String(scores.error)}</EmptyDescription>
      </Notice>
    );
  if (rows.length === 0)
    return (
      <Notice icon="list--checked" title="No scorecards yet">
        <EmptyDescription>Each workspace an import writes is scored against its source: coverage, edges, checks, routing, cost and repeatability.</EmptyDescription>
      </Notice>
    );
  return (
    <ul className="min-h-0 flex-1 divide-y overflow-y-auto" aria-label="Scorecards">
      {rows.map((r) => {
        const failed = r.failed.length;
        const change = r.before === undefined ? null : r.before - failed;
        return (
          <li key={`${r.import} ${r.at}`}>
            <Link
              to="/import"
              search={{ id: r.import }}
              className="grid w-full grid-cols-[96px_minmax(0,1fr)_auto] items-center gap-3 px-6 py-3 text-left outline-none hover:bg-state-hover focus-visible:bg-accent"
            >
              <RunBadge state={failed ? "failed" : "passed"} label={failed ? `${failed} failed` : "All pass"} className="justify-self-start" />
              <span className="min-w-0">
                <span className="block truncate text-sm font-medium">{r.name}</span>
                <span className="block truncate text-xs text-muted-foreground">
                  {failed ? `Fails ${r.failed.join(", ")}` : `${r.passed} gates pass`}
                  {r.tracked > 0 && `, ${r.tracked} tracked`}
                </span>
                <span className="block truncate font-mono type-meta text-muted-foreground">{r.output}</span>
              </span>
              <span className="text-right text-xs text-muted-foreground">
                <span className="block">{ago(r.at)}</span>
                {change !== null && (
                  <span className="block">{change > 0 ? `${change} fewer failing` : change < 0 ? `${-change} more failing` : "no change"} than before</span>
                )}
              </span>
            </Link>
          </li>
        );
      })}
    </ul>
  );
}

/** One tool run: when, how it went, what it printed and the issues it raised. */
function RunDetails({ job, onClose }: { job?: ToolJob; onClose: () => void }) {
  const label = job && HEALTH_TOOLS.find((h) => h.tool === job.tool && h.run === job.run)?.label;
  const failed = job?.state === "done" && !job.passed;
  return (
    <DetailSheet
      open={!!job}
      onClose={onClose}
      wide
      kind="Tool run"
      badge={job && <RunBadge state={stateOf(job)} className="self-start" />}
      title={label ?? (job ? `${job.tool} ${job.run}` : "")}
      description={job && <span className="font-mono text-xs">{job.tool} {job.run}</span>}
    >
      {job && (
        <>
          <SheetSection title="The run" defaultOpen>
            <dl className="flex flex-col gap-1.5">
              <Fact label="Started">{new Date(job.started).toLocaleString()}</Fact>
              <Fact label="Outcome">{outcome(job)}</Fact>
              <Fact label="Changes">{job.safety === "read-only" ? "None: read-only" : job.safety === "writes-workspace" ? "Writes workspace files" : "Writes outside the workspace"}</Fact>
              <Fact label="Network">{job.network ? "Uses it" : "None"}</Fact>
            </dl>
          </SheetSection>
          {job.issues.length > 0 && (
            <SheetSection title="Issues it raised" count={job.issues.length} defaultOpen>
              <ul className="flex flex-col gap-2 text-sm">
                {job.issues.map((i, n) => (
                  <li key={n} className="flex flex-col gap-0.5">
                    <span>{i.summary}</span>
                    <span className="font-mono type-meta text-muted-foreground">{i.check}</span>
                  </li>
                ))}
              </ul>
            </SheetSection>
          )}
          <SheetSection title="Output" defaultOpen={!failed || !job.stderr}>
            <CopyBlock text={job.stdout || "(nothing printed)"} className="max-h-96 border" />
          </SheetSection>
          {job.stderr && (
            <SheetSection title="Errors" defaultOpen={failed}>
              <CopyBlock text={job.stderr} className="max-h-96 border" />
            </SheetSection>
          )}
        </>
      )}
    </DetailSheet>
  );
}

/** One issue as a row: its severity, what's wrong, and where. */
function IssueRow({ i, selected, onSelect, nested }: { i: HealthIssue; selected?: string; onSelect: (id: string) => void; nested?: boolean }) {
  return (
    <HealthRow current={selected === i.id} onClick={() => onSelect(i.id)} nested={nested}>
      <span className="grid grid-cols-[20px_minmax(0,1fr)_auto] items-center gap-3">
        <SeverityIcon severity={i.severity} />
        <span className="min-w-0">
          <span className="type-body-strong block truncate">{plain(i.summary)}</span>
          <span className="type-meta block truncate font-mono text-muted-foreground">{issuePlace(i)}</span>
        </span>
        <FixMark paths={i.nodes} />
      </span>
    </HealthRow>
  );
}

/**
 * Issues that share a check, as one row that opens to them. The row is a toggle (`aria-expanded`)
 * and the check's own action sits at its end; the whole row highlights, and pressing the action
 * never opens the group.
 */
function CheckGroupItem({ g, remedy, withAction, selected, onSelect, onReview }: {
  g: CheckGroup<HealthIssue>;
  remedy: Remedy;
  withAction: boolean;
  selected?: string;
  onSelect: (id: string) => void;
  onReview: () => void;
}) {
  const [open, setOpen] = useState(() => g.issues.some((i) => i.id === selected));
  const id = useId();
  return (
    <>
      <HealthRow
        expanded={open}
        controls={id}
        onClick={() => setOpen(!open)}
        action={<RemedyAction remedy={remedy} checks={[g.check]} count={g.issues.length} onReview={onReview} small />}
        hideAction={!withAction}
      >
        <span className="grid grid-cols-[20px_minmax(0,1fr)_auto_auto] items-center gap-3">
          <SeverityIcon severity={g.worst} />
          <span className="min-w-0">
            <span className="type-body-strong block truncate">{groupTitle(g)}</span>
            <span className="type-meta block truncate text-muted-foreground">
              {counted(g.issues.length, "issue")}{g.files > g.issues.length && ` over ${counted(g.files, "file")}`} · <span className="font-mono">{g.check}</span>
            </span>
          </span>
          {/* A folded group shows a loader while any of its files is being fixed (D192). */}
          <FixMark paths={[...new Set(g.issues.flatMap((i) => i.nodes))]} />
          <span className={cn("flex pr-1 text-muted-foreground transition-transform motion-reduce:transition-none", open && "rotate-90")}><Icon name="chevron--right" /></span>
        </span>
      </HealthRow>
      {open && (
        <ul id={id} className="divide-y border-t bg-accent/20" aria-label={groupTitle(g)}>
          {g.issues.map((i) => (
            <li key={i.id}>
              <IssueRow i={i} selected={selected} onSelect={onSelect} nested />
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

/** The action a remedy offers, for all its issues or one check's. */
function RemedyAction({ remedy, checks, count, onReview, small }: { remedy: Remedy; checks: string[]; count: number; onReview: () => void; small?: boolean }) {
  // One check's action is secondary to its section's, so it's an outline button (same height).
  const variant = small ? "outline" : "default";
  if (remedy === "waiting") return <Button variant={variant} onClick={onReview}><Icon name="test-tool" /> Review</Button>;
  if (remedy === "automatic") return <DraftAutomatic checks={checks} variant={variant} label={small ? "Draft these" : `Draft ${counted(count, "fix", "fixes")}`} />;
  // Across kinds of fix it's a bulk fix, made and committed; one kind is drafted for review.
  if (remedy === "agent") return <AgentFix scope={{ checks }} variant={variant} label={small ? "Draft these" : checks.length > 1 ? `Fix ${count.toLocaleString()}` : "Draft fixes"} />;
  return null;
}

/**
 * The issues grouped by what fixes them (F21): drafted and waiting, fixes the app makes, fixes an
 * agent can draft, your decisions, and the migration. Within each, issues that share a check are
 * one group you can open, worst first, so 52 long descriptions read as one thing to do.
 */
function IssueGroups({ rows, selected, onSelect, onReview }: {
  rows: HealthIssue[];
  selected?: string;
  onSelect: (id: string) => void;
  onReview: () => void;
}) {
  const { hints, ctx } = useRemedyContext();
  const sections = byRemedy(rows, hints, ctx);
  // While Claude is fixing, its group's header shows only the run's progress (D192).
  const fixing = !!useFixProgress().job;
  // Upkeep is Synapse's (D193): a quiet log, folded until asked for.
  const [upkeepOpen, setUpkeepOpen] = useState(false);
  return (
    <div className="min-h-0 flex-1 overflow-y-auto" aria-label="Issues by what fixes them">
      {sections.map(({ remedy, groups, count }) => {
        const r = REMEDY[remedy];
        const checks = groups.map((g) => g.check);
        const folded = remedy === "upkeep" && !upkeepOpen;
        return (
          <section key={remedy} aria-labelledby={`remedy-${remedy}`} className="border-b last:border-b-0">
            {/* Each group's header is a tinted band in its own tone, so one group reads apart
                from the next (Sean's review of round 2). */}
            <header className={cn("flex flex-wrap items-start gap-x-3 gap-y-2 px-6 pt-4 pb-3", TONE_BAND[r.tone])}>
              <span className={cn("mt-0.5 flex", TONE_INK[r.tone])}><Icon name={r.icon} /></span>
              <div className="flex min-w-0 flex-1 flex-col gap-0.5">
                <h2 id={`remedy-${remedy}`} className="type-section-title">
                  {r.title} <span className={cn("font-normal tabular-nums", TONE_INK[r.tone])}>{count}</span>
                </h2>
                {/* The band's own ink: muted grey on a tint falls under APCA Bronze in light mode, and
                    the hue sets the line apart from the title above it. */}
                {!(remedy === "agent" && fixing) && <p className={cn("type-support type-measure", TONE_INK[r.tone])}>{r.does}</p>}
                {remedy === "agent" && <AgentFixStatus className={TONE_INK[r.tone]} />}
              </div>
              <RemedyAction remedy={remedy} checks={checks} count={count} onReview={onReview} />
              {remedy === "upkeep" && (
                <Button variant="ghost" aria-expanded={upkeepOpen} onClick={() => setUpkeepOpen(!upkeepOpen)}>
                  {upkeepOpen ? "Hide" : "Show what it's doing"}
                </Button>
              )}
            </header>
            {!folded && <ul className="divide-y border-t" aria-label={r.title}>
              {groups.map((g) =>
                g.issues.length === 1 ? (
                  <li key={g.check}>
                    <IssueRow i={g.issues[0]} selected={selected} onSelect={onSelect} />
                  </li>
                ) : (
                  <li key={g.check}>
                    <CheckGroupItem g={g} remedy={remedy} withAction={groups.length > 1} selected={selected} onSelect={onSelect} onReview={onReview} />
                  </li>
                ),
              )}
              {remedy === "upkeep" && (
                <li className="type-support px-6 py-3 text-muted-foreground">
                  {groups.map((g) => (
                    <p key={g.check}>
                      <span className="font-medium text-foreground">{groupTitle(g)}:</span> {hints.upkeep?.[g.check]}.
                    </p>
                  ))}
                </li>
              )}
            </ul>}
          </section>
        );
      })}
    </div>
  );
}

function Notice({ icon, title, children }: { icon: IconName; title: string; children?: React.ReactNode }) {
  return (
    <Empty>
      <EmptyHeader>
        <EmptyMedia variant="icon">
          <Icon name={icon} />
        </EmptyMedia>
        <EmptyTitle>{title}</EmptyTitle>
        {children}
      </EmptyHeader>
    </Empty>
  );
}

/**
 * One issue list for the whole workspace (D84). Each row names the check that found it and where.
 * The issues come from the built-in checks (`sy-check`). Before migration, rules that only
 * model v1 has are one grouped item each (D88).
 */
export function HealthView() {
  const { issue, severity, tab, fix, run, remedy, from } = useSearch({ from: "/health" });
  const navigate = useNavigate({ from: "/health" });
  const overview = useQuery(overviewQuery);
  const history = useQuery(historyQuery);
  const proposals = useQuery(proposalsQuery);
  const all = overview.data?.issues ?? [];
  const rows = all.filter((i) => !severity || i.severity === severity);
  // Nothing is selected until you pick a row: the sheet opens with the selection (F1).
  const selected = all.find((i) => i.id === issue);
  // Upkeep isn't yours to count (D193); it's still listed, folded, at the end.
  const yours = forYou(all, overview.data ?? {});
  const counts = severityCounts(yours);
  const waiting = (proposals.data ?? []).filter((p) => p.state === "proposed");
  const fixes = tab === "fixes";
  const tools = tab === "tools";
  const scoresTab = tab === "scores";
  const chosenFix = (proposals.data ?? []).find((p) => p.id === fix);
  const jobs = useQuery({ ...toolJobsQuery, enabled: tools });
  const chosenRun = (jobs.data ?? []).find((j) => j.id === run);

  return (
    <Page place="health">
      {scoresTab ? null : tools ? (
        <RunDetails job={chosenRun} onClose={() => navigate({ search: (prev) => ({ ...prev, run: undefined }), replace: true })} />
      ) : fixes ? (
        <ProposalDetails proposal={chosenFix} onClose={() => navigate({ search: (prev) => ({ ...prev, fix: undefined }), replace: true })} />
      ) : remedy && !selected ? (
        <DecisionsSheet
          open
          onClose={() => navigate({ search: (prev) => ({ ...prev, remedy: undefined }), replace: true })}
          onPick={(id) => navigate({ search: (prev) => ({ ...prev, issue: id, remedy: undefined, from: "decision" }) })}
        />
      ) : (
        <IssueDetails
          issue={selected}
          onClose={() => navigate({ search: (prev) => ({ ...prev, issue: undefined, from: undefined }), replace: true })}
          onBack={from === "decision" ? () => navigate({ search: (prev) => ({ ...prev, issue: undefined, from: undefined, remedy: "decision" }) }) : undefined}
        />
      )}
      <PaneBar className="items-stretch gap-3 px-6">
        <Tabs
          value={tab ?? "issues"}
          onValueChange={(v) =>
            navigate({ search: (prev) => ({ ...prev, tab: v === "fixes" || v === "tools" || v === "scores" ? v : undefined }), replace: true })
          }
        >
          <TabsList variant="line" size="fill">
            <TabsTrigger value="issues">
              Issues <span className="tabular-nums">{yours.length}</span>
            </TabsTrigger>
            <TabsTrigger value="fixes">
              Waiting fixes <span className="tabular-nums">{waiting.length}</span>
            </TabsTrigger>
            <TabsTrigger value="tools">Tools</TabsTrigger>
            <TabsTrigger value="scores">Create and import</TabsTrigger>
          </TabsList>
        </Tabs>
        <div className="flex-1" />
        <div className="self-center">
          <Trend runs={history.data ?? []} />
        </div>
      </PaneBar>
      {scoresTab ? (
        <Scores />
      ) : tools ? (
        <Tools selected={chosenRun?.id} onSelect={(id) => navigate({ search: (prev) => ({ ...prev, run: id }), replace: true })} />
      ) : fixes ? (
        <Fixes selected={chosenFix?.id} onSelect={(id) => navigate({ search: (prev) => ({ ...prev, fix: id }), replace: true })} />
      ) : (
      <>
      <PaneBar className="h-auto min-h-12 flex-wrap gap-1.5 px-6 py-1.5">
        {/* One filter at a time; pressing the active one again clears it back to all. */}
        <ToggleGroup spacing={0}
          variant="outline"
          aria-label="Filter by severity"
          value={[severity ?? "all"]}
          onValueChange={(v: string[]) => {
            const next = v.find((x) => x !== (severity ?? "all")) ?? "all";
            navigate({ search: (prev) => ({ ...prev, severity: next === "all" ? undefined : (next as Severity) }), replace: true });
          }}
        >
          {(["all", ...SEVERITIES] as const).map((s) => (
            // Pressed uses the primary fill: Unicron's muted fill is about 1.1:1 against the background,
            // under the 3:1 a state needs (WCAG 1.4.11). Proposed upstream as a toggle fix.
            <ToggleGroupItem key={s} value={s}>
              {s[0].toUpperCase() + s.slice(1)}
              <span className="tabular-nums">{s === "all" ? yours.length : counts[s]}</span>
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
        <div className="flex-1" />
        {overview.data?.source === "sample" && <SampleTag />}
      </PaneBar>

      {overview.isPending ? (
        <Notice icon="hourglass" title="Reading the workspace…" />
      ) : overview.isError ? (
        <Notice icon="warning" title="Couldn't read the workspace">
          <EmptyDescription>{String(overview.error)}</EmptyDescription>
          <Button variant="outline" onClick={() => overview.refetch()}>Try again</Button>
        </Notice>
      ) : rows.length === 0 ? (
        <Notice icon="checkmark--outline" title={severity ? `No ${severity} issues` : "No issues"}>
          <EmptyDescription>The index found nothing at this level.</EmptyDescription>
        </Notice>
      ) : (
        <IssueGroups
          rows={rows}
          selected={selected?.id}
          onSelect={(id) => navigate({ search: (prev) => ({ ...prev, issue: id }), replace: true })}
          onReview={() => navigate({ search: (prev) => ({ ...prev, tab: "fixes", issue: undefined }), replace: true })}
        />
      )}
      </>
      )}
    </Page>
  );
}
