// Checks (Sean's design decision 2, option A, 2027-01-01): every finding as a few things to do, in
// one plain list, worst first. Each row says what is wrong and why in plain words and has one button;
// who fixes it shows once it's open. The head holds the filter (upkeep, the migration, what you left
// for later, a severity) and "Fix 3" for what can be fixed at once. The open check stands beside the
// list (shared/list-detail).
import { useEffect, type ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate, useSearch } from "@tanstack/react-router";
import {
  AdaptiveMenu, AdaptiveMenuGroup, AdaptiveMenuItem, AdaptiveMenuSeparator, AppFrameInset, Badge, Banner, Button, Chip, ChipRemove,
  IconButton, TruncatedText, useAppFrame,
} from "@unicron/ui";
import brand from "@brand/brand.json";
import { AgentFixStatus, useFixProgress, useRemedyContext, useReview } from "@/components/Remedies";
import { arrive } from "@/lib/arrive";
import { historyQuery, proposalsQuery, severityCounts, type HealthIssue, type Run } from "@/lib/engine";
import { counted, forYou, groupLine, groupTitle, leftUntil } from "@/lib/remedy";
import { Gone, ListDetail, NothingChosen, ViewsRow, choosesFirst, useAddressSelection, useBlockInHead, useCopyItemLink } from "@/shared/list-detail";
import { ListRead, type EmptyWords } from "@/shared/list-states";
import { RowWithActions, type RowAction, type RowActions } from "@/shared/row-actions";
import { PlaceHead } from "@/shared/PlaceHead";
import { SeverityMark } from "@/shared/severity";
import { SEVERITIES, SEVERITY_MARK } from "@/shared/severity-marks";
import { useShellActions } from "@/shell/actions";
import { useCostCheck, useDraftFixes } from "./actions";
import { CheckDetail } from "./CheckDetail";
import { FixesView } from "./fixes/FixesView";
import { fixesOf } from "@/shared/review/model";
import { harnessesQuery } from "@/shared/queries";
import { chipCounts, chipOf, findRow, fixersOf, listOf, rowAct, sectionsOf, count3, type Act, type Fixers, type Row, type Show } from "./model";
import { dayWords } from "./days";
import { useLeave } from "./Leave";
import type { Search, Severity } from "./route";
import { ToolsView } from "./Tools";
import { DigestView } from "./findings/DigestView";
import { ProposalsView } from "./proposals/ProposalsView";
import { FindingsView } from "./findings/FindingsView";
import { CorrectionsView } from "./corrections/CorrectionsView";
import { CleanupView } from "./cleanup/CleanupView";

const clock = (at: number) => new Date(at).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });

/** The three views, with what each holds. Shared by all three, so the row never moves between them. */
export function useViews() {
  const proposals = useQuery(proposalsQuery);
  const harnesses = useQuery(harnessesQuery);
  // The fixes that wait: a harness change waits under Harnesses instead (shared/review/model.ts).
  const waiting = fixesOf(proposals.data ?? [], harnesses.data?.proposals).filter((p) => p.state === "proposed").length;
  return [
    { id: "checks" as const, label: "Checks" },
    // Findings and the weekly digest (L7.2, SY-50 and SY-55).
    { id: "findings" as const, label: "Findings" },
    { id: "fixes" as const, label: "Fixes", count: proposals.data ? waiting : undefined },
    // Tools sits under Library in the sidebar, and the weekly digest opens from Findings (the approved redesign's four views).
    // Course corrections (L3.7, SY-51).
    { id: "corrections" as const, label: "Corrections" },
    // The growth loop's proposals and "make this a skill" (L7.1, L7.3; SY-52).
    { id: "proposals" as const, label: "Proposals" },
    // The clean-up scan (L6.10, SY-53).
    { id: "cleanup" as const, label: "Clean-up" },
  ];
}

/** The head of any of Checks' views: the overline and title of the view, then the views row. */
export function ChecksHead({ overline, title, count, sub, actions, waiting, view }: {
  overline: string;
  title: string;
  count?: number;
  /** One line under the title on what the view holds (Findings, the digest). */
  sub?: string;
  /** The view's own controls at the end of the head. */
  actions?: ReactNode;
  /** The needs-you block under the head; a view with no detail beside it always shows it there. */
  waiting?: boolean;
  /** The view the row marks, for a view without a tab of its own (the digest marks Findings; Tools marks none). */
  view?: string;
}) {
  const frame = useAppFrame();
  const views = useViews();
  const { checkAgain } = useShellActions();
  const blockHere = useBlockInHead();
  return (
    <PlaceHead
      overline={overline}
      title={title}
      count={count}
      // Beside the detail the block stands at its top; on a desktop "Check again" is in the status line.
      waiting={waiting ?? blockHere}
      actions={actions ?? (frame.phone ? <Button variant="ghost" size="sm" onClick={checkAgain}>Check again</Button> : undefined)}
      below={
        <>
          {sub && <p className="type-body pb-4 text-text-secondary">{sub}</p>}
          <ViewsRow label="Checks' views" views={views} value={view as (typeof views)[number]["id"] | undefined} clears={["check", "issue", "fix", "run", "show", "severity", "remedy", "from", "digest", "correction", "offer", "group"]} />
        </>
      }
    />
  );
}

/**
 * Critical and high issues over the last runs, oldest to newest, as a small line. The same numbers
 * are in its words, so it never rests on the picture alone. It moves to History with that place's
 * rebuild (Y-22); until then it stays here, at the list's foot.
 */
function Trend({ runs }: { runs: Run[] }) {
  const points = [...runs].reverse().map((r) => r.critical + r.high);
  if (points.length < 2) return null;
  const max = Math.max(...points, 1);
  const w = 120, h = 24;
  const xy = points.map((v, i) => `${((i / (points.length - 1)) * w).toFixed(1)},${(h - (v / max) * (h - 2) - 1).toFixed(1)}`);
  const label = `Critical and high issues over the last ${counted(points.length, "run")}: from ${points[0]} to ${points[points.length - 1]}`;
  return (
    <p className="type-caption flex items-center gap-3 text-text-label">
      <svg width={w} height={h} viewBox={`0 0 ${w} ${h}`} aria-hidden>
        <polyline points={xy.join(" ")} fill="none" stroke="currentColor" strokeWidth="1.5" />
      </svg>
      <span>{label}</span>
    </p>
  );
}

/** A row's place in the run going now (D192): fixing, then fixed, or needs a look. */
function RunBadgeFor({ paths, fallback = null }: { paths: string[]; fallback?: ReactNode }) {
  const { job, drafting, finished } = useFixProgress();
  if (!job) return fallback;
  if (paths.some((p) => drafting.has(p))) return <Badge tone="live">Fixing</Badge>;
  const states = paths.map((p) => finished.get(p)).filter(Boolean);
  if (states.length === 0) return fallback;
  return states.every((s) => s === "drafted") ? <Badge tone="success">Fixed</Badge> : <Badge tone="warning">Needs a look</Badge>;
}

/**
 * "Fix 3": every row that can be fixed without a choice. One press where one of the app and the
 * agent fixes them all; where both do, a menu says who fixes how many, since an agent's run has its
 * cost check first.
 */
function FixAll({ fixers }: { fixers: Fixers }) {
  const draft = useDraftFixes();
  const cost = useCostCheck({ checks: fixers.agent });
  const running = !!useFixProgress().job;
  // While a run is going, its progress stands in for the button (D192).
  const agent = running ? 0 : fixers.agent.length;
  const app = fixers.app.length;
  const n = app + agent;
  if (n === 0) return null;
  const button = <Button variant="secondary" loading={draft.isPending}>Fix {count3(n)}</Button>;
  const byApp = () => draft.mutate(fixers.app);
  return (
    <>
      {app > 0 && agent > 0 ? (
        <AdaptiveMenu title="Fix" align="end" trigger={button}>
          <AdaptiveMenuItem icon="tools" count={app} onSelect={byApp}>{brand.name} fixes</AdaptiveMenuItem>
          <AdaptiveMenuItem icon="bot" count={agent} onSelect={cost.open}>Claude Code fixes</AdaptiveMenuItem>
        </AdaptiveMenu>
      ) : (
        <Button variant="secondary" loading={draft.isPending} onClick={app > 0 ? byApp : cost.open}>Fix {count3(n)}</Button>
      )}
      {fixers.agent.length > 0 && cost.slot}
    </>
  );
}

/**
 * The row's actions, declared once (shared/row-actions; States / 01): a right swipe opens the
 * check; a left swipe reveals the row's own action. An agent's fix opens the cost check and stops
 * (nothing that spends runs from a swipe); the app's own fix writes only a proposal to review, so a
 * full swipe may run it; Review opens the review, where the person approves. A choice has none: it
 * is made in the open check.
 */
function checkRowActions({ act, run, open, copyLink, disabled }: { act: Act | null; run: () => void; open: () => void; copyLink: () => void; disabled: boolean }): RowActions {
  const trailing: RowAction[] = [];
  if (act?.kind === "agent") trailing.push({ label: "Fix", long: "Fix with Claude Code", icon: "bot", confirm: true, review: run, disabled });
  else if (act?.kind === "draft") trailing.push({ label: "Fix", icon: "tools", reversible: true, run, disabled });
  else if (act?.kind === "review") trailing.push({ label: "Review", long: "Review fix", icon: "test-tool", confirm: true, review: run });
  else if (act?.kind === "back") trailing.push({ label: "Bring back", icon: "undo", reversible: true, run, disabled });
  return {
    leading: { label: "Open", icon: "document", reversible: true, run: open },
    trailing,
    menu: [{ label: "Copy link", icon: "link", run: copyLink }],
  };
}

/** One check with all its issues, as a row: what is wrong, one line on why, and one button. */
function CheckRow({ row, selected, onSelect, onReview, until }: {
  row: Row<HealthIssue>;
  selected: boolean;
  onSelect: () => void;
  onReview: () => void;
  /** Left for later: the day it comes back. */
  until?: string;
}) {
  const frame = useAppFrame();
  const g = row.group;
  const title = groupTitle(g);
  const act = rowAct(row);
  const draft = useDraftFixes();
  const leave = useLeave();
  const cost = useCostCheck({ checks: [g.check] });
  const running = !!useFixProgress().job;
  const copyLink = useCopyItemLink({ to: "/health", search: { check: row.key } });
  const paths = [...new Set(g.issues.flatMap((i) => i.nodes))];
  const run = {
    choose: onSelect,
    review: onReview,
    draft: () => draft.mutate([g.check]),
    agent: cost.open,
    back: () => leave.mutate({ ids: g.issues.map((i) => i.id), until: null }),
  }[act?.kind ?? "choose"];
  const busy = draft.isPending || leave.isPending;
  // While a run is going, its progress stands in for an agent's button (D192).
  const button = act && !(act.kind === "agent" && running) ? act : null;
  return (
    <>
      <RowWithActions
        actions={checkRowActions({ act, run, open: onSelect, copyLink, disabled: busy || (act?.kind === "agent" && running) })}
        leading={<SeverityMark severity={g.worst} />}
        title={<TruncatedText lines={2}>{title}</TruncatedText>}
        detail={until ? `Back on ${dayWords(until)}` : groupLine(g)}
        badge={running ? <RunBadgeFor paths={paths} /> : undefined}
        selected={selected}
        onClick={onSelect}
        // A desktop row ends with its action; on a phone the action is in the swipe and the row's menu, so the title has the width.
        action={button && !frame.phone ? <Button variant="secondary" aria-label={`${button.word}: ${title}`} loading={busy} onClick={run}>{button.word}</Button> : undefined}
      />
      {act?.kind === "agent" && cost.slot}
    </>
  );
}

const SHOW_WORD: Record<Show, string> = { failing: "Failing", upkeep: "Upkeep", migration: "Migration", left: "Left for later" };

/** What the list shows, in one menu: what is failing, upkeep, the migration, what you left for later; then a severity. */
function Filter({ shows, show, onShow, counts, severity, onSeverity }: {
  shows: { id: Show; count: number }[];
  show: Show;
  onShow: (s: Show) => void;
  counts: Record<Severity, number>;
  severity?: Severity;
  onSeverity: (s?: Severity) => void;
}) {
  return (
    <AdaptiveMenu title="Filter" align="end" trigger={<IconButton label="Filter" icon="filter" />}>
      <AdaptiveMenuGroup label="Show">
        {shows.map((x) => <AdaptiveMenuItem key={x.id} count={x.count} current={show === x.id} onSelect={() => onShow(x.id)}>{SHOW_WORD[x.id]}</AdaptiveMenuItem>)}
      </AdaptiveMenuGroup>
      <AdaptiveMenuSeparator />
      <AdaptiveMenuGroup label="Severity">
        {SEVERITIES.map((s) => (
          <AdaptiveMenuItem key={s} icon={SEVERITY_MARK[s].icon} count={counts[s]} current={severity === s} onSelect={() => onSeverity(severity === s ? undefined : s)}>
            {SEVERITY_MARK[s].word}
          </AdaptiveMenuItem>
        ))}
      </AdaptiveMenuGroup>
    </AdaptiveMenu>
  );
}

function ChecksList({ s }: { s: Search }) {
  const frame = useAppFrame();
  const navigate = useNavigate({ from: "/health" });
  const { overview, hints, ctx, waiting } = useRemedyContext();
  const history = useQuery(historyQuery);
  const review = useReview();
  const { checkAgain } = useShellActions();
  const [, select] = useAddressSelection("check", ["issue"]);

  const all = overview.data?.issues ?? [];
  const show: Show = s.show ?? "failing";
  // The head and the filter count every check, whatever severity is filtered to.
  const everything = sectionsOf(all, hints, ctx);
  const chips = chipCounts(everything);
  const filtered = s.severity ? sectionsOf(all.filter((i) => i.severity === s.severity), hints, ctx) : everything;
  const rows = listOf(filtered, show);
  const fixers = fixersOf(listOf(everything, "failing"));
  const migrating = overview.data ? !overview.data.migrated : false;

  // What the address opens: an issue a link names, else a check's row, wherever it is listed.
  const named = findRow(everything, { check: s.check, issue: s.issue });
  // Beside the detail, Failing opens its first row by itself: it puts what needs you first (4.0).
  // `remedy=decision` opens the first one that is yours to settle.
  const lead = (s.remedy === "decision" ? rows.find((r) => r.remedy === "decision") : undefined) ?? rows[0];
  const first = choosesFirst({ needsFirst: show === "failing", split: frame.split, selected: s.check ?? s.issue, first: lead?.key });
  const open = named ?? (first ? lead : undefined);
  const lost = !!(s.check || s.issue) && !named && !!overview.data;

  // A link to a check the filter hides shows where it is, so its row is in the list.
  const chipOfNamed = named ? chipOf(named) : undefined;
  useEffect(() => {
    if (chipOfNamed && chipOfNamed !== show) void navigate({ search: (prev) => ({ ...prev, show: chipOfNamed === "failing" ? undefined : chipOfNamed }), replace: true });
  }, [chipOfNamed, show, navigate]);

  const clear = () => void navigate({ search: (prev) => ({ ...prev, check: undefined, issue: undefined }), replace: true });
  const setSeverity = (severity?: Severity) => void navigate({ search: (prev) => ({ ...prev, severity }), replace: true });
  const yours = forYou(all, hints);

  const setShow = (v: Show) => void navigate({ search: (prev) => ({ ...prev, show: v === "failing" ? undefined : v, check: undefined, issue: undefined, remedy: undefined }), replace: true });
  const shows = (["failing", "upkeep", "migration", "left"] as const)
    // The migration only until the workspace has migrated (D88); what you left only when there is some.
    .filter((x) => x === "failing" || x === "upkeep" || x === show || (x === "migration" ? migrating : chips.left > 0))
    .map((id) => ({ id, count: chips[id] }));

  // What the list says when it holds nothing: a severity with no match, nothing failing, or an empty chip.
  const emptyWords: EmptyWords = s.severity
    ? { title: "Nothing at this level.", actionLabel: "Clear filter", onAction: () => setSeverity(undefined) }
    : show === "failing"
      ? {
          title: "Nothing is failing.",
          body: overview.data ? `${counted(overview.data.report.seen, "file")} checked at ${clock(overview.dataUpdatedAt)}.` : undefined,
          actionLabel: "Check again",
          onAction: checkAgain,
        }
      : { overline: `${SHOW_WORD[show]} · 0`, title: show === "upkeep" ? "Nothing in upkeep." : show === "left" ? "Nothing left for later." : "Nothing waits on the migration." };
  // Until the workspace is read the head says only where this is: no count is invented.
  const known = !!overview.data;

  const list = (
    <>
      <ChecksHead
        overline={known ? `Checks · ${count3(chips.failing)} failing` : "Checks"}
        title="Checks"
        count={known ? chips.failing : undefined}
        actions={
          known ? (
            <>
              <Filter shows={shows} show={show} onShow={setShow} counts={severityCounts(yours)} severity={s.severity} onSeverity={setSeverity} />
              <FixAll fixers={fixers} />
            </>
          ) : undefined
        }
      />
      {known && (show !== "failing" || s.severity) && (
        <AppFrameInset>
          <div className="flex flex-wrap items-center gap-2 pb-4">
            {show !== "failing" && (
              <Chip>
                {SHOW_WORD[show]}
                <ChipRemove label="Show what is failing" onClick={() => setShow("failing")} />
              </Chip>
            )}
            {s.severity && (
              <Chip>
                {SEVERITY_MARK[s.severity].word}
                <ChipRemove label="Clear severity filter" onClick={() => setSeverity(undefined)} />
              </Chip>
            )}
          </div>
        </AppFrameInset>
      )}
      <div className="flex flex-col gap-8 pb-8">
        <ListRead
          name="Checks"
          loadingLabel="Reading the workspace"
          read={overview}
          empty={rows.length === 0}
          emptyWords={emptyWords}
          failedTitle="Couldn't read the workspace"
        >
          {show === "upkeep" && (
            <AppFrameInset>
              <p className="type-caption text-text-label">{brand.name} looks after these. Nothing for you to do.</p>
            </AppFrameInset>
          )}
          {show === "migration" && (
            <AppFrameInset>
              <Banner tone="info" title="The model migration fixes these everywhere at once." />
            </AppFrameInset>
          )}
          {/* The run's progress while it goes, then its one result line (D192). */}
          {show === "failing" && (
            <div className="has-[>:empty]:hidden">
              <AppFrameInset>
                <AgentFixStatus />
              </AppFrameInset>
            </div>
          )}
          <ul aria-label={SHOW_WORD[show]} className="flex flex-col">
            {rows.map((row) => (
              <CheckRow
                key={row.key}
                row={row}
                selected={frame.split && open?.key === row.key}
                onSelect={() => select(row.key)}
                onReview={() => review(waiting.find((p) => row.group.issues.some((i) => i.nodes.some((n) => p.files.includes(n))))?.id)}
                until={row.remedy === "left" ? row.group.issues.map((i) => leftUntil(i, hints)).filter((d) => !!d).sort()[0] : undefined}
              />
            ))}
          </ul>
        </ListRead>
        {known && show === "failing" && (
          <AppFrameInset>
            <Trend runs={history.data ?? []} />
            {/* A desktop has it in the status line; a phone's head holds the filter and the fixes. */}
            {frame.phone && rows.length > 0 && <Button variant="ghost" size="sm" onClick={checkAgain}>Check again</Button>}
          </AppFrameInset>
        )}
      </div>
    </>
  );

  const detail = open ? (
    <CheckDetail key={open.key} row={open} issue={s.issue} as="column" onLeft={clear} />
  ) : (
    <AppFrameInset>{lost ? <Gone onBack={clear} /> : <NothingChosen section="Checks" thing="a check" />}</AppFrameInset>
  );

  return (
    <ListDetail
      label="Checks"
      thing="a check"
      list={list}
      detail={detail}
      // Below the expanded width only what the address names is pushed: a row the list chose by itself never covers it.
      open={!!named || lost}
      onBack={clear}
      onRefresh={checkAgain}
    />
  );
}

/**
 * Checks: one list for the whole workspace (D84), with its fixes and its tools as views. The
 * scorecards that were a fourth view here live on Imports now, and their old address goes there.
 */
export function ChecksView() {
  const s = useSearch({ from: "/health" });
  const navigate = useNavigate();
  const moved = s.tab === "scores";
  // The scorecards' old address lands on them where they are now: Imports' Scorecards section.
  useEffect(() => {
    if (moved) void navigate({ to: "/import", replace: true }).then(() => arrive("scorecards"));
  }, [moved, navigate]);
  if (moved) return null;
  if (s.tab === "fixes") return <FixesView fix={s.fix} />;
  if (s.tab === "tools") return <ToolsView run={s.run} />;
  if (s.tab === "findings") return <FindingsView />;
  if (s.tab === "digest") return <DigestView digest={s.digest} />;
  if (s.tab === "corrections") return <CorrectionsView correction={s.correction} />;
  if (s.tab === "proposals") return <ProposalsView fix={s.fix} offer={s.offer} />;
  if (s.tab === "cleanup") return <CleanupView group={s.group} />;
  return <ChecksList s={s} />;
}
