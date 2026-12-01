// Checks (the briefs' Y-07, on the drawn Mobile / 03, Mobile / 04 and Desktop / 03): every
// finding as a few things to do, each with the action that fixes it. The page head, the views
// (Checks, Fixes, Tools), the chips (Failing, Upkeep, Migration), then the list in groups by what
// fixes them, beside the open check's detail. It proves the list + detail pattern every section
// uses (shared/list-detail).
import { useEffect, type ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate, useSearch } from "@tanstack/react-router";
import {
  AdaptiveMenu, AdaptiveMenuItem, AppFrameInset, Badge, Banner, Button, Chip, ChipRemove, FilterChip, FilterChipGroup,
  IconButton, SectionHeader, TruncatedText, useAppFrame,
} from "@unicron/ui";
import brand from "@brand/brand.json";
import { AgentFixStatus, useFixProgress, useRemedyContext, useReview } from "@/components/Remedies";
import { arrive } from "@/lib/arrive";
import { historyQuery, proposalsQuery, severityCounts, type HealthIssue, type Run } from "@/lib/engine";
import { counted, forYou, groupTitle, remedyTitle } from "@/lib/remedy";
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
import { actionWords, chipCounts, findRow, headerAction, metaLine, rowAction, sectionsOf, shownBy, count3, type HeaderAction, type Row, type Section, type Show } from "./model";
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

/** A group's or a row's action as a small text button: Review, Draft n at once, or the cost check. */
function RunRemedy({ action, onReview, scopeLabel }: { action: HeaderAction; onReview: () => void; scopeLabel: string }) {
  const draft = useDraftFixes();
  const cost = useCostCheck({ checks: action.kind === "review" ? [] : action.checks });
  const running = !!useFixProgress().job;
  // While a run is going, its progress stands in for the button (D192).
  if (action.kind === "agent" && running) return null;
  const words = actionWords(action);
  // The words alone would name every group's button the same; the name says which group or check.
  const name = `${words}: ${scopeLabel}`;
  if (action.kind === "review") return <Button variant="ghost" size="sm" aria-label={name} onClick={onReview}>{words}</Button>;
  if (action.kind === "draft")
    return <Button variant="ghost" size="sm" aria-label={name} loading={draft.isPending} onClick={() => draft.mutate(action.checks)}>{words}</Button>;
  return (
    <>
      <Button variant="ghost" size="sm" aria-label={name} onClick={cost.open}>{words}</Button>
      {cost.slot}
    </>
  );
}

/**
 * What a row's own remedy does, once, for the row's button, its swipe and its menu: draft at once
 * (free, a proposal to review), open the cost check before an agent, or open the waiting review.
 */
function useRowRemedy(action: HeaderAction | null, onReview: () => void) {
  const draft = useDraftFixes();
  const cost = useCostCheck({ checks: action && action.kind !== "review" ? action.checks : [] });
  const running = !!useFixProgress().job;
  return { draft, cost, running, onReview };
}

/**
 * The row's actions, declared once (shared/row-actions; States / 01): a right swipe opens the
 * check; a left swipe reveals the remedy's own action. Fix opens the cost check and stops
 * (nothing that spends runs from a swipe); Draft drafts, which writes only a proposal to review,
 * so a full swipe may run it; Review opens the review, where the person approves. A decision has
 * none. "Ignore" is left out until the service can record and undo it (app spec, gap 4).
 */
function checkRowActions({ action, open, copyLink, remedy }: {
  action: HeaderAction | null;
  open: () => void;
  copyLink: () => void;
  remedy: ReturnType<typeof useRowRemedy>;
}): RowActions {
  const trailing: RowAction[] = [];
  if (action?.kind === "agent") trailing.push({ label: "Fix", long: "Fix with Claude Code", icon: "bot", confirm: true, review: remedy.cost.open, disabled: remedy.running });
  else if (action?.kind === "draft") trailing.push({ label: "Draft", long: "Draft fix", icon: "tools", reversible: true, run: () => remedy.draft.mutate(action.checks), disabled: remedy.draft.isPending });
  else if (action?.kind === "review") trailing.push({ label: "Review", long: "Review fix", icon: "test-tool", confirm: true, review: remedy.onReview });
  return {
    leading: { label: "Open", icon: "document", reversible: true, run: open },
    trailing,
    menu: [{ label: "Copy link", icon: "link", run: copyLink }],
  };
}

/** One check with all its issues, as a row. Its trailing action is for this check alone and never opens the row. */
function CheckRow({ row, selected, onSelect, onReview, readOnly, how }: {
  row: Row<HealthIssue>;
  selected: boolean;
  onSelect: () => void;
  onReview: () => void;
  /** Upkeep and the migration: nothing to press but the row itself. */
  readOnly?: boolean;
  /** Upkeep: how the app resolves it. */
  how?: string;
}) {
  const frame = useAppFrame();
  const g = row.group;
  const title = groupTitle(g);
  const action = readOnly ? null : rowAction(row);
  const remedy = useRowRemedy(action, onReview);
  const copyLink = useCopyItemLink({ to: "/health", search: { check: row.key } });
  const paths = [...new Set(g.issues.flatMap((i) => i.nodes))];
  // While a run is going, its progress stands in for an agent's button (D192).
  const button = action && !(action.kind === "agent" && remedy.running) ? action : null;
  const run = button?.kind === "review" ? onReview : button?.kind === "draft" ? () => remedy.draft.mutate(button.checks) : remedy.cost.open;
  return (
    <>
      <RowWithActions
        actions={checkRowActions({ action, open: onSelect, copyLink, remedy })}
        leading={<SeverityMark severity={g.worst} />}
        title={<TruncatedText lines={2}>{title}</TruncatedText>}
        meta={<span className="font-mono">{metaLine(g)}</span>}
        metaStyle="plain"
        detail={how ? how[0].toUpperCase() + how.slice(1) : undefined}
        // The run's own word while one goes; otherwise the severity, in words at the row's end (the approved redesign).
        badge={<RunBadgeFor paths={paths} fallback={<Badge>{SEVERITY_MARK[g.worst].word}</Badge>} />}
        selected={selected}
        onClick={onSelect}
        // A desktop row ends with its action; on a phone the action is in the swipe and the row's menu, so the title has the width.
        action={
          button && !frame.phone ? (
            <Button variant="ghost" size="sm" aria-label={`${actionWords(button)}: ${title}`} loading={button.kind === "draft" && remedy.draft.isPending} onClick={run}>
              {actionWords(button)}
            </Button>
          ) : undefined
        }
      />
      {action?.kind === "agent" && remedy.cost.slot}
    </>
  );
}

const SHOW_WORD: Record<Show, string> = { failing: "Failing", upkeep: "Upkeep", migration: "Migration" };

/** The severity filter: a menu of the five levels with how many each holds, one at a time. */
function SeverityFilter({ counts, severity, onChange }: { counts: Record<Severity, number>; severity?: Severity; onChange: (s?: Severity) => void }) {
  return (
    <AdaptiveMenu title="Severity" trigger={<IconButton label="Severity" icon="filter" />}>
      {SEVERITIES.map((s) => (
        <AdaptiveMenuItem key={s} icon={SEVERITY_MARK[s].icon} count={counts[s]} current={severity === s} onSelect={() => onChange(severity === s ? undefined : s)}>
          {SEVERITY_MARK[s].word}
        </AdaptiveMenuItem>
      ))}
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
  // The head and the chips count every check, whatever severity is filtered to.
  const everything = sectionsOf(all, hints, ctx);
  const chips = chipCounts(everything);
  const filtered = s.severity ? sectionsOf(all.filter((i) => i.severity === s.severity), hints, ctx) : everything;
  const sections = shownBy(filtered, show);
  const rows = sections.flatMap((x) => x.rows);
  const migrating = overview.data ? !overview.data.migrated : false;

  // What the address opens: an issue a link names, else a check's row, wherever it is listed.
  const named = findRow(everything, { check: s.check, issue: s.issue });
  // Beside the detail, Failing opens its first row by itself: it puts what needs you first (4.0).
  const first = choosesFirst({ needsFirst: show === "failing", split: frame.split, selected: s.check ?? s.issue, first: rows[0]?.key });
  const open = named ?? (first ? rows[0] : undefined);
  const lost = !!(s.check || s.issue) && !named && !!overview.data;

  // `remedy=decision` lands on its group (the decisions sheet folded into the list).
  useEffect(() => {
    if (s.remedy === "decision" && overview.data) arrive("group-decision");
  }, [s.remedy, overview.data]);
  // A link to a check under another chip shows that chip, so its row is in the list.
  const chipOfNamed = named ? (named.remedy === "upkeep" ? "upkeep" : named.remedy === "migration" ? "migration" : "failing") : undefined;
  useEffect(() => {
    if (chipOfNamed && chipOfNamed !== show) void navigate({ search: (prev) => ({ ...prev, show: chipOfNamed === "failing" ? undefined : chipOfNamed }), replace: true });
  }, [chipOfNamed, show, navigate]);

  const clear = () => void navigate({ search: (prev) => ({ ...prev, check: undefined, issue: undefined }), replace: true });
  const toFixes = () => void navigate({ search: { tab: "fixes" } });
  const setSeverity = (severity?: Severity) => void navigate({ search: (prev) => ({ ...prev, severity }), replace: true });
  const yours = forYou(all, hints);

  const group = (section: Section<HealthIssue>) => {
    const action = show === "failing" ? headerAction(section) : null;
    const title = remedyTitle(section.remedy, brand.name);
    return (
      <section key={section.remedy} data-item={`group-${section.remedy}`} className="flex flex-col gap-3">
        <SectionHeader
          title={title}
          count={section.rows.length}
          inset={frame.phone}
          action={action ? <RunRemedy action={action} onReview={toFixes} scopeLabel={title} /> : undefined}
        />
        {/* The run's progress while it goes, then its one result line (D192; Y-08 rebuilds it). */}
        {section.remedy === "agent" && (
          <AppFrameInset>
            <AgentFixStatus />
          </AppFrameInset>
        )}
        <ul aria-label={title} className="flex flex-col">
          {section.rows.map((row) => (
            <CheckRow
              key={row.key}
              row={row}
              selected={frame.split && open?.key === row.key}
              onSelect={() => select(row.key)}
              onReview={() => review(waiting.find((p) => row.group.issues.some((i) => i.nodes.some((n) => p.files.includes(n))))?.id)}
              readOnly={show !== "failing"}
              how={section.remedy === "upkeep" ? hints.upkeep?.[row.group.check] : undefined}
            />
          ))}
        </ul>
      </section>
    );
  };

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
      : { overline: `${SHOW_WORD[show]} · 0`, title: show === "upkeep" ? "Nothing in upkeep." : "Nothing waits on the migration." };
  // Until the workspace is read the head says only where this is: no count is invented.
  const known = !!overview.data;

  const list = (
    <>
      <ChecksHead overline={known ? `Checks · ${count3(chips.failing)} failing` : "Checks"} title="Checks" count={known ? chips.failing : undefined} />
      {known && (
        <AppFrameInset>
          <div className="flex flex-wrap items-center gap-2 pb-6">
            <FilterChipGroup
              label="Show"
              scroll
              value={show}
              onValueChange={(v) => void navigate({ search: (prev) => ({ ...prev, show: v === "upkeep" || v === "migration" ? v : undefined, check: undefined, issue: undefined, remedy: undefined }), replace: true })}
              action={<SeverityFilter counts={severityCounts(yours)} severity={s.severity} onChange={setSeverity} />}
            >
              <FilterChip value="failing" count={chips.failing}>{SHOW_WORD.failing}</FilterChip>
              <FilterChip value="upkeep" count={chips.upkeep}>{SHOW_WORD.upkeep}</FilterChip>
              {/* Only until the workspace has migrated (D88). */}
              {migrating && <FilterChip value="migration" count={chips.migration}>{SHOW_WORD.migration}</FilterChip>}
            </FilterChipGroup>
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
          {sections.map(group)}
        </ListRead>
        {known && show === "failing" && (
          <AppFrameInset>
            <Trend runs={history.data ?? []} />
          </AppFrameInset>
        )}
      </div>
    </>
  );

  const detail = open ? (
    <CheckDetail key={open.key} row={open} issue={s.issue} as="column" />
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
