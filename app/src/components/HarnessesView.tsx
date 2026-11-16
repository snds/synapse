import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link, useNavigate, useSearch } from "@tanstack/react-router";
import { Badge, type BadgeTone, Button, Icon, Skeleton, ToggleGroup, ToggleGroupItem, cn, formatNavCount } from "@unicron/ui";
import { AppFrameInset, Banner, FieldRow, FieldRowAction, FieldRowValue, ListRow, SectionHeader, toast, TruncatedText, useAppFrame } from "@unicron/ui";
import { DetailColumn, ListDetail, NothingChosen, useBlockInHead, ViewsRow } from "@/shared/list-detail";
import { hrefTo } from "@/shell/nav";
import { ListRead } from "@/shared/list-states";
import { PlaceHead } from "@/shared/PlaceHead";
import { DetailSheet, Fact, SheetSection } from "@/components/DetailSheet";
import { Page } from "@/components/Page";
import { api, projectsQuery } from "@/lib/engine";
import { useEffect, useRef, useState } from "react";
import { useWhen } from "@/components/settings/region-prefs";
import { usePref } from "@/components/settings/store";
import { harnessesQuery, verdictWords, type CalibrationRow, type HarnessCriterion, type HarnessProposal, type HarnessRow, type Harnesses, type RunRow, type UnreadableTool, type WorkspaceCheck } from "@/lib/harnesses";
import { calibrationDue, codeSpans, heldReason, homeCount, homes, needsYou, newestFirst, resultWords, supplyNote, waitingOnYou, WORKSPACE_ENTRY } from "@/lib/harness-summary";
import { Term } from "@/components/Term";
import { ClockTime } from "@/shared/ClockTime";

/** A result's color: pass reads as positive, fail as danger, anything waiting as a warning. */
function tone(result: string): string {
  if (result === "pass") return "text-positive-text";
  if (result === "fail") return "text-danger-text";
  if (result === "blocked" || result === "unknown") return "text-warning-text";
  return "text-muted-foreground";
}

/** The same verdicts as Badge tones, so a run's state Badge is styled by Unicron, not by a class. */
function badgeTone(result: string): BadgeTone {
  if (result === "pass") return "success";
  if (result === "fail") return "critical";
  if (result === "blocked" || result === "unknown") return "warning";
  return "neutral";
}

const LEVEL: Record<HarnessCriterion["level"], string> = { must: "Must", "must-not": "Must not", should: "Should" };

/** A note from the gate, with its backticked ids shown as code rather than as marks. */
function Note({ text }: { text: string }) {
  return (
    <>
      {codeSpans(text).map((p, i) =>
        p.code ? (
          <span key={i} className="font-mono">
            {p.text}
          </span>
        ) : (
          p.text
        ),
      )}
    </>
  );
}

/** A proposal by its title, opened where it's reviewed (Y-09): a harness change under Harnesses' Review, any other in Checks' Fixes. */
function ProposalLink({ id, proposals }: { id: string; proposals: HarnessProposal[] }) {
  const title = proposals.find((p) => p.id === id)?.title ?? id;
  return proposals.some((p) => p.id === id) ? (
    <Link to="/harnesses" search={{ tab: "review", proposal: id }} className="text-sm underline">
      {title}
    </Link>
  ) : (
    <Link to="/health" search={{ tab: "fixes", fix: id }} className="text-sm underline">
      {title}
    </Link>
  );
}

/** How a criterion is decided, in a few words, with the word explained on hover. */
function DecidedBy({ c }: { c: HarnessCriterion }) {
  if (c.class === "measured")
    return c.built ? (
      <>
        <Term id="measured" /> by <span className="font-mono">{c.check}</span>
      </>
    ) : (
      <>
        <Term id="measured" /> once built; until then <Term id="person">you decide</Term> (<span className="font-mono">{c.check}</span>)
      </>
    );
  if (c.class === "judged")
    return c.counts ? (
      <Term id="judged" />
    ) : (
      <>
        <Term id="judged" />, <Term id="not-counted">not counted</Term>
      </>
    );
  if (c.class === "person") return <Term id="person" />;
  return <>Not bound yet: {c.check}</>;
}

/**
 * The version, at a glance. A badge, sized to sit in a row's title line: Unicron's Chip is a
 * removable tag at 28 px tall, which made harness rows taller than run rows (Sean's round-3 notes).
 */
function Version({ v }: { v: number }) {
  return (
    <Badge variant="outline">
      <span className="tabular-nums">v{v}</span>
    </Badge>
  );
}

function HarnessSheet({ h, onClose }: { h?: HarnessRow; onClose: () => void }) {
  const s = h && supplyNote(h);
  return (
    <DetailSheet
      open={!!h}
      onClose={onClose}
      kind="Harness"
      title={h?.title}
      description={
        h && (
          <span className="flex flex-wrap items-center gap-2">
            <Version v={h.version} />
            <span>
              {h.id} · {h.domain}
            </span>
          </span>
        )
      }
      badge={h && !h.reviewed ? <Badge variant="destructive">Not reviewed</Badge> : undefined}
    >
      {h && s && (
        <>
          <SheetSection title="Guidance in this workspace" defaultOpen>
            <p className="text-sm">
              <span className="tabular-nums">{s.pct}%</span> <Term id="supplied">supplied</Term>. {s.text}
            </p>
            <dl className="flex flex-col gap-4">
              <Fact label="Defined in">{h.source}</Fact>
            </dl>
            {!h.reviewed && (
              <p className="flex items-start gap-2 rounded-md bg-danger-surface px-3 py-2 text-sm text-danger-text">
                <Icon name="rule--cancelled" /> This copy's hash isn't one a review approved, so the gate refuses it. Change a harness through a proposal.
              </p>
            )}
          </SheetSection>
          <SheetSection title="Criteria" count={h.criteria.length} defaultOpen>
            <ul className="flex flex-col gap-3">
              {h.criteria.map((c) => (
                <li key={c.id} className="flex flex-col gap-0.5">
                  <span className="text-sm">
                    <span className="font-mono text-xs text-muted-foreground">{c.id}</span> <span className="font-medium">{LEVEL[c.level]}:</span> {c.statement}
                  </span>
                  <span className="text-xs text-muted-foreground">
                    <DecidedBy c={c} />
                  </span>
                  {c.gaps.map((g) => (
                    <span key={g} className="text-xs text-muted-foreground">
                      Less guidance here: {g}
                    </span>
                  ))}
                </li>
              ))}
            </ul>
          </SheetSection>
        </>
      )}
    </DetailSheet>
  );
}

/** One run: each criterion's result, and the person's call where the gate waits for one (D140). */
export function RunSheet({ r, h, proposals, onClose }: { r?: RunRow; h?: HarnessRow; proposals: HarnessProposal[]; onClose: () => void }) {
  const queries = useQueryClient();
  const when = useWhen();
  const changed = r && heldReason(r) === "harness-changed";
  const decide = useMutation({
    mutationFn: (v: { criterion: string; result: "pass" | "fail" }) => api("harness_decide", { run: r?.run, ...v }),
    onSuccess: (_, v) => {
      void queries.invalidateQueries({ queryKey: ["harnesses"] });
      // The run is also an ask in its project's checklist (plan 14 §12.3).
      void queries.invalidateQueries({ queryKey: ["work"] });
      toast(`Recorded ${v.criterion} as ${v.result}. It counts the next time the run is gated.`);
    },
    onError: (e) => toast.error(`Not recorded: ${String(e)}`),
  });
  return (
    <DetailSheet
      open={!!r}
      onClose={onClose}
      kind="Run"
      // Titled by its task, so two runs of one task read apart by their verdicts (round 3, R4 F8).
      title={r && (r.task || "A run with no task given")}
      badge={
        r && (
          <Badge tone={badgeTone(r.result)}>
            {verdictWords(r)}
          </Badge>
        )
      }
      description={
        r && (
          <>
            {r.harness} · <Term id="attempt">attempt</Term> {r.attempts}, {when(r.at)} · <Term id={r.mode === "ship" ? "ship-mode" : "explore-mode"} />
          </>
        )
      }
    >
      {r && (
        <>
          {waitingOnYou(r).length > 0 && (
            <SheetSection title="Your decision" count={waitingOnYou(r).length} defaultOpen>
              <p className="text-sm text-muted-foreground">
                Only you can decide {waitingOnYou(r).length === 1 ? "this criterion" : "these criteria"}. The run stays held until you do.
              </p>
              <ul className="flex flex-col gap-3">
                {waitingOnYou(r).map((id) => (
                  <li key={id} className="flex flex-col gap-2">
                    <span className="text-sm">
                      <span className="font-mono text-xs text-muted-foreground">{id}</span> {h?.criteria.find((x) => x.id === id)?.statement}
                    </span>
                    <div className="flex gap-2">
                      <Button variant="outline" disabled={decide.isPending} onClick={() => decide.mutate({ criterion: id, result: "pass" })}>
                        <Icon name="checkmark" /> It meets this
                      </Button>
                      <Button variant="outline" disabled={decide.isPending} onClick={() => decide.mutate({ criterion: id, result: "fail" })}>
                        <Icon name="close" /> It doesn't
                      </Button>
                    </div>
                  </li>
                ))}
              </ul>
            </SheetSection>
          )}
          {/*
            A changed harness can't be decided through: the gate refuses it until a review approves
            the change, so this says why and where the review is, instead of asking (R4 F2, V2 f17).
          */}
          {changed && (
            <SheetSection title="Why it's blocked" defaultOpen>
              <p className="text-sm">
                The <Term id="harness-changed">harness changed</Term>: {r.harness} isn't the version a review approved. The gate won't pass this run, and no decision of
                yours can change that.
              </p>
              <p className="text-sm">
                {r.proposals.length > 0
                  ? "Review the change below. Once it's applied, the agent's next check uses the new version."
                  : "Change a harness through a proposal. Once one is applied, the agent's next check uses the new version."}
              </p>
              {r.proposals.length > 0 && (
                <ul className="flex flex-col gap-1">
                  {r.proposals.map((p) => (
                    <li key={p}>
                      <ProposalLink id={p} proposals={proposals} />
                    </li>
                  ))}
                </ul>
              )}
              {r.blocked?.note && (
                <p className="text-xs text-muted-foreground">
                  <Note text={r.blocked.note} />
                </p>
              )}
            </SheetSection>
          )}
          {/* "Your decision" already says what a person-held run needs; the gate's own note is for other holds. */}
          {!changed && r.blocked?.note && !(heldReason(r) === "needs-person" && waitingOnYou(r).length > 0) && (
            <SheetSection title="Why it's blocked" defaultOpen>
              <p className="text-sm">
                <Note text={r.blocked.note} />
              </p>
            </SheetSection>
          )}
          <SheetSection title="Criteria" count={r.criteria.length} defaultOpen={waitingOnYou(r).length === 0}>
            <ul className="flex flex-col gap-3">
              {r.criteria.map((c) => {
                // Decisions are taken in "Your decision" above; this lists every result.
                const decided = r.decisions[c.id];
                const statement = h?.criteria.find((x) => x.id === c.id)?.statement;
                return (
                  <li key={c.id} className="flex flex-col gap-1">
                    <span className="flex items-center gap-2 text-sm">
                      <span className="font-mono text-xs text-muted-foreground">{c.id}</span>
                      <span className={tone(c.result)}>{resultWords(c.result)}</span>
                      <span className="text-xs text-muted-foreground">
                        <Term id={c.class === "person" ? "person" : c.class === "judged" ? "judged" : "measured"}>{c.class === "person" ? "you" : c.class}</Term>
                        {!c.counted && (
                          <>
                            {" · "}
                            <Term id="not-counted">not counted</Term>
                          </>
                        )}
                      </span>
                    </span>
                    {statement && <span className="text-sm">{statement}</span>}
                    {/* On a changed harness every criterion carries the same refusal; "Why it's blocked" says it once. */}
                    {c.note && !changed && (
                      <span className="text-xs text-muted-foreground">
                        <Note text={c.note} />
                      </span>
                    )}
                    {decided && (
                      <span className="text-xs text-muted-foreground">
                        {decided.result === "pass" ? "You decided it meets this" : "You decided it doesn't meet this"}, {when(decided.at)}
                      </span>
                    )}
                  </li>
                );
              })}
            </ul>
          </SheetSection>
          {!changed && r.proposals.length > 0 && (
            <SheetSection title="Proposals filed in this run" count={r.proposals.length}>
              <p className="text-xs text-muted-foreground">A proposal never changes this run's verdict.</p>
              <ul className="flex flex-col gap-1">
                {r.proposals.map((p) => (
                  <li key={p}>
                    <ProposalLink id={p} proposals={proposals} />
                  </li>
                ))}
              </ul>
            </SheetSection>
          )}
        </>
      )}
    </DetailSheet>
  );
}

/**
 * A workspace tool that implements checks (D143). A merged version whose intent lock replays is
 * trusted by its merge (Stage H, I1), so most rows only say so. A row asks for you only when no
 * merge can vouch for the version, and then it says why, before offering to approve it by hand.
 */
export function ToolRow({ t }: { t: WorkspaceCheck }) {
  const queries = useQueryClient();
  const [confirming, setConfirming] = useState(false);
  // The confirmation opens where the button was: bring it into view and put focus on Cancel, the
  // safe choice, so focus isn't lost with the button (round 3, R4 F3).
  const panel = useRef<HTMLDivElement>(null);
  const cancel = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (!confirming) return;
    panel.current?.scrollIntoView({ block: "nearest", behavior: "smooth" });
    cancel.current?.focus({ preventScroll: true });
  }, [confirming]);
  const refresh = () => void queries.invalidateQueries({ queryKey: ["harnesses"] });
  const trust = useMutation({
    mutationFn: () => api("harness_trust_tool", { tool: t.tool }),
    onSuccess: () => {
      setConfirming(false);
      refresh();
      toast(`Approved ${t.tool}. A change to it needs approving or merging again.`);
    },
    onError: (e) => toast.error(`Not approved: ${String(e)}`),
  });
  const revoke = useMutation({
    mutationFn: () => api("harness_trust_tool", { tool: t.tool, revoke: true }),
    onSuccess: () => {
      refresh();
      toast(`Revoked ${t.tool}. Its checks come to you until it's trusted again.`);
    },
    onError: (e) => toast.error(`Not revoked: ${String(e)}`),
  });
  const check = useMutation({
    mutationFn: () => api("harness_intent", {}),
    onSuccess: refresh,
    onError: (e) => toast.error(`Couldn't check it: ${String(e)}`),
  });
  const unchecked = !t.trusted && t.why.startsWith("Merged");
  return (
    <li className="flex flex-col gap-2 px-4 py-2">
      <div className="flex items-center gap-3">
        <span className="min-w-0 flex-1">
          <span className="block truncate text-sm">{t.tool}</span>
          <span className="block text-xs text-muted-foreground">
            <Note text={t.why} />
          </span>
        </span>
        {t.trusted ? (
          // Withdrawing only tightens the gate, so it needs no confirmation (D144).
          <Button variant="outline" disabled={revoke.isPending} onClick={() => revoke.mutate()}>
            Revoke
          </Button>
        ) : unchecked ? (
          <Button variant="outline" disabled={check.isPending} onClick={() => check.mutate()}>
            <Icon name="security" /> {check.isPending ? "Checking…" : "Check now"}
          </Button>
        ) : (
          !confirming && (
            <Button variant="outline" onClick={() => setConfirming(true)}>
              Approve this version…
            </Button>
          )
        )}
      </div>
      {confirming && (
        <div ref={panel} role="group" aria-label={`Approve ${t.tool}`} className="flex flex-col gap-2 rounded-md bg-accent px-3 py-2 text-sm">
          <p>
            {t.tool} would decide {t.implements.length === 1 ? "a check" : `${t.implements.length} checks`} for every harness here, and no merge vouches for this
            version. Approve it only if you know what changed in it.
          </p>
          {/* What approving approves: every file its hash covers, each one a click from being read (R4 F4). */}
          {t.files.length > 0 && (
            <div className="flex flex-col gap-1">
              <p className="text-xs text-muted-foreground">
                Approving covers {t.files.length === 1 ? "this file" : `these ${t.files.length} files`} as they are now. Any change to one needs approving again.
              </p>
              <ul className="flex flex-col gap-0.5">
                {t.files.map((f) => (
                  <li key={f}>
                    <Link to="/library" search={{ file: f }} className="font-mono text-xs underline">
                      {f}
                    </Link>
                    {f === t.manifest && <span className="text-xs text-muted-foreground"> · what it runs and what it checks</span>}
                    {f === t.entry && f !== t.manifest && <span className="text-xs text-muted-foreground"> · the script</span>}
                  </li>
                ))}
              </ul>
            </div>
          )}
          <div className="flex gap-2">
            <Button ref={cancel} variant="outline" onClick={() => setConfirming(false)}>
              Cancel
            </Button>
            <Button disabled={trust.isPending} onClick={() => trust.mutate()}>
              Approve
            </Button>
          </div>
        </div>
      )}
    </li>
  );
}

/** Rows in the shape of what's coming while the harnesses are read (R4 f15): Unicron's list-row skeleton. */
function Loading() {
  return (
    <div role="status" aria-label="Reading the harnesses" className="flex flex-col gap-6">
      {[2, 3].map((n, i) => (
        <div key={i} className="flex flex-col gap-1">
          {Array.from({ length: n }, (_, j) => (
            <Skeleton key={j} variant="row" />
          ))}
        </div>
      ))}
    </div>
  );
}

function Section({ title, count, children }: { title: string; count?: number; children: React.ReactNode }) {
  return (
    <section aria-label={title}>
      <h2 className="flex items-center gap-2 pb-1.5 type-group-title">
        {title} {count !== undefined && <Badge variant="outline">{count}</Badge>}
      </h2>
      {children}
    </section>
  );
}

// Focus draws a ring, not only a tint: a tint read as hover (round 3, R4 F1).
const rowClass = (on: boolean) =>
  cn(
    "grid w-full items-center gap-3 px-4 py-2 text-left outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset",
    on ? "bg-primary-soft text-foreground edge-l" : "hover:bg-state-hover",
  );


/** What an agent app's reach to the gate means for you, in a sentence. */
function gateSentence(label: string, canBlock: boolean): string {
  return canBlock
    ? `${label} checks its work against the harness before it says it's done, and fixes what fails.`
    : `${label} can ask the gate, but can't stop itself from finishing; your CI catches what it skips.`;
}

/**
 * Harnesses (Stage H item 14): what good work looks like here and whether the gate can decide it,
 * every recent run's verdict, the proposals waiting for review, and how each agent app reaches the
 * gate.
 */
const CADENCE_LABEL: Record<string, string> = { weekly: "Weekly", monthly: "Monthly", quarterly: "Quarterly", off: "Off" };

/**
 * Calibration rounds (plan 15, D158, D160): how close a tool's reviews come to your own notes,
 * round by round, and how often a round is due. Only counts are shown; your notes stay sealed.
 */
/**
 * Tool manifests the app couldn't read. Their checks aren't run or trusted, so they're named here
 * with why instead of left out; most often the manifest uses a field this version doesn't know yet.
 */
function UnreadableSection({ rows }: { rows: UnreadableTool[] }) {
  return (
    <Section title="Couldn't be read" count={rows.length}>
      <p className="pb-2 text-xs text-muted-foreground">
        These tools aren't run or trusted until their manifest can be read. If one uses something this version of the app doesn't know yet, update the app.
      </p>
      <ul className="divide-y rounded-lg border bg-card">
        {rows.map((r) => (
          <li key={r.path} className="flex flex-col gap-0.5 px-4 py-2">
            <span className="truncate text-sm">{r.path}</span>
            <span className="text-xs text-danger-text">{r.why}</span>
          </li>
        ))}
      </ul>
    </Section>
  );
}

function CalibrationSection({ rows }: { rows: CalibrationRow[] }) {
  const cadence = usePref<string>("calibration.cadence", "monthly", ["everywhere"]);
  const day = useWhen("day");
  return (
    <Section title="Calibration" count={rows.length}>
      <div className="flex flex-wrap items-center gap-3 pb-2">
        <p className="flex-1 text-xs text-muted-foreground">
          Every so often you write your own notes on a few pieces of work first, then fresh sessions review the same work without memory or your notes, and the
          app counts how many of your notes they raised. A round that's due shows up as an ask in its project.
        </p>
        <ToggleGroup spacing={0} variant="outline" aria-label="How often a round is due" value={[cadence.value]} onValueChange={(v: string[]) => v[0] && cadence.set(v[0])}>
          {Object.entries(CADENCE_LABEL).map(([k, label]) => (
            <ToggleGroupItem key={k} value={k}>
              {label}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
      </div>
      <ul className="divide-y rounded-lg border bg-card">
        {rows.map((r) => {
          const last = r.rounds.at(-1);
          const due = calibrationDue(r, cadence.value);
          return (
            <li key={r.tool} className="flex flex-col gap-1 px-4 py-2">
              <span className="flex items-center gap-2">
                <span className="flex-1 text-sm">{r.tool}</span>
                <span className={cn("text-xs", due ? "text-foreground" : "text-muted-foreground")}>
                  {due ? "A round is due" : cadence.value === "off" ? "Rounds are off" : "Up to date"}
                </span>
              </span>
              <span className="text-xs text-muted-foreground">
                {last ? `Last round ${day(`${last.date}T00:00:00Z`)}: ${last.line}.` : "No round yet."}
                {r.rounds.length > 1 && ` ${r.rounds.length} rounds so far.`}
              </span>
            </li>
          );
        })}
      </ul>
    </Section>
  );
}

export function HarnessesView() {
  const search = useSearch({ from: "/harnesses" });
  const navigate = useNavigate({ from: "/harnesses" });
  const when = useWhen();
  const frame = useAppFrame();
  const q = useQuery(harnessesQuery);
  const d = q.data;
  const runs = d ? newestFirst(d.runs) : [];
  const harness = d?.harnesses.find((h) => h.id === search.harness);
  const run = d?.runs.find((r) => r.run === search.run);
  // A harness change under review (`tab=review`) has no screen of its own yet: it shows the first view.
  const tab = search.tab === "review" ? undefined : search.tab;
  const set = (s: { harness?: string; run?: string }) => void navigate({ search: (prev) => ({ ...prev, harness: s.harness, run: s.run }) });
  const you = d && needsYou(d);
  const projects = useQuery(projectsQuery);
  const where = d && projects.data ? homes(d, projects.data.map((p) => p.path)) : null;
  const places = where
    ? [
        ...(homeCount(where.workspace) > 0 ? [{ path: WORKSPACE_ENTRY, title: "Workspace", count: homeCount(where.workspace) }] : []),
        ...[...where.projects].map(([path, h]) => ({ path, title: projects.data?.find((p) => p.path === path)?.title ?? path, count: homeCount(h) })),
      ]
    : [];
  const waiting = places.reduce((n, p) => n + p.count, 0);
  const views = useHarnessViews();
  const asks = d?.tools.filter((t) => !t.trusted) ?? [];
  const trusted = d?.tools.filter((t) => t.trusted) ?? [];
  // The first view is the drawn list (Mobile / 10, Desktop / 07): Proposed, then Active, the harness beside it.
  if (!tab) {
    const notices = d && you && (
      <AppFrameInset>
        <div className="flex flex-col gap-3 pb-6 empty:hidden">
          {/* What waits for you lives in its project (plan 14 §12.3): here, one line pointing there. */}
          {places.length > 0 && (
            <p className="type-body">
              {waiting === 1 ? "1 decision waits" : `${waiting} decisions wait`} for you in {places.length === 1 ? "its project" : "their projects"}.
            </p>
          )}
          {you.brokenChecks > 0 && (
            <Banner
              tone="critical"
              title={`${you.brokenChecks} built-in ${you.brokenChecks === 1 ? "check fails" : "checks fail"} ${you.brokenChecks === 1 ? "its" : "their"} own self-test`}
              body="Their verdicts can't be trusted. Update the app."
            />
          )}
        </div>
      </AppFrameInset>
    );
    return (
      <HarnessesList
        harnesses={q}
        selected={harness}
        run={run && <RunSheet r={run} h={d?.harnesses.find((x) => x.id === run.harness)} proposals={d?.proposals ?? []} onClose={() => set({})} />}
        named={!!search.harness || !!run}
        notices={notices}
        waitingIn={places}
        onPick={(id) => void navigate({ search: (prev) => ({ ...prev, harness: id }), replace: frame.split })}
        onBack={() => set({})}
      />
    );
  }
  return (
    <Page place="harnesses">
      <HarnessSheet h={harness} onClose={() => set({})} />
      <RunSheet r={run} h={d?.harnesses.find((x) => x.id === run?.harness)} proposals={d?.proposals ?? []} onClose={() => set({})} />
      {/* The same views row as the list's (Y-16): a view is a link like any other. */}
      <AppFrameInset>
        <div className="pt-2">
          <ViewsRow label="Harnesses' views" views={views} clears={["harness", "run", "proposal"]} />
        </div>
      </AppFrameInset>
      <div className="mx-auto flex w-full max-w-5xl flex-col gap-6 p-6">
        {q.error && <p className="text-sm text-danger-text">Couldn't read the harnesses: {String(q.error)}</p>}
        {q.isPending && <Loading />}
        {d && you && !tab && (
          <>
            {/* What waits for you lives in its project (plan 14 §12.3): here, one line pointing there. */}
            {places.length > 0 && (
              <p className="flex flex-wrap items-center gap-x-2 gap-y-1 rounded-lg border bg-card px-4 py-3 text-sm">
                <Icon name="scales" />
                <span>
                  {waiting === 1 ? "1 decision waits" : `${waiting} decisions wait`} for you in {places.length === 1 ? "its project" : "their projects"}:
                </span>
                {places.map((p, n) => (
                  <span key={p.path}>
                    <Link to="/projects" search={{ project: p.path }} className="text-primary-text underline-offset-2 hover:underline focus-visible:underline outline-none">
                      {p.title}
                    </Link>{" "}
                    <span className="tabular-nums text-muted-foreground">({p.count})</span>
                    {n < places.length - 1 ? " ·" : ""}
                  </span>
                ))}
              </p>
            )}
            {you.brokenChecks > 0 && (
              <p className="flex items-center gap-3 rounded-lg border px-4 py-2 text-sm text-danger-text">
                <Icon name="warning" />
                <span className="flex-1">
                  {you.brokenChecks} built-in {you.brokenChecks === 1 ? "check fails" : "checks fail"} {you.brokenChecks === 1 ? "its" : "their"} own self-test, so{" "}
                  {you.brokenChecks === 1 ? "its" : "their"} verdicts can't be trusted. Update the app.
                </span>
              </p>
            )}

            <Section title="Harnesses" count={d.harnesses.length}>
              <ul className="divide-y rounded-lg border bg-card">
                {d.harnesses.map((h) => {
                  const s = supplyNote(h);
                  const yours = h.criteria.filter((c) => c.class === "person" || (c.class === "measured" && !c.built)).length;
                  return (
                    <li key={h.id}>
                      <button type="button" aria-current={harness?.id === h.id ? "true" : undefined} onClick={() => set({ harness: h.id })} className={cn(rowClass(harness?.id === h.id), "grid-cols-[1fr_auto_auto]")}>
                        <span className="flex min-w-0 flex-col">
                          <span className="flex min-w-0 items-center gap-2">
                            <span className="truncate text-sm">{h.title}</span>
                            <Version v={h.version} />
                          </span>
                          <span className="truncate text-xs text-muted-foreground">
                            {h.id} · {h.source}
                            {!h.reviewed && <span className="text-danger-text"> · not reviewed</span>}
                          </span>
                        </span>
                        {/* Supply is information, not a fault: never coloured as a warning (Sean's review). */}
                        <span className="text-xs text-muted-foreground tabular-nums">{s.pct}% supplied</span>
                        <span className="text-xs text-muted-foreground tabular-nums">{yours > 0 ? `${yours} decided by you` : "all checked automatically"}</span>
                      </button>
                    </li>
                  );
                })}
              </ul>
            </Section>
          </>
        )}

        {d && tab === "runs" && (
          <Section title="Recent runs" count={d.runs.length}>
            {d.runs.length === 0 ? (
              <p className="text-sm text-muted-foreground">
                No runs yet. A run starts when an agent checks its work against a harness, from Claude Code's stop hook or the MCP server.
              </p>
            ) : (
              <ul className="divide-y rounded-lg border bg-card">
                {runs.map((r) => (
                  <li key={r.run}>
                    <button type="button" aria-current={run?.run === r.run ? "true" : undefined} onClick={() => set({ run: r.run })} className={cn(rowClass(run?.run === r.run), "grid-cols-[1fr_auto_auto]")}>
                      <span className="flex min-w-0 flex-col">
                        <span className={cn("truncate text-sm", !r.task && "italic text-muted-foreground")}>{r.task || "No task given"}</span>
                        <span className="truncate text-xs text-muted-foreground">
                          {r.harness} · {when(r.at)}
                        </span>
                      </span>
                      <span className={cn("text-xs", tone(r.result))}>{verdictWords(r)}</span>
                      <span className="text-xs text-muted-foreground tabular-nums">
                        <Term id="attempt">{r.attempts === 1 ? "1 attempt" : `${r.attempts} attempts`}</Term>
                      </span>
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </Section>
        )}

        {d && tab === "checkers" && (
          <>
            {(d.unreadable?.length ?? 0) > 0 && <UnreadableSection rows={d.unreadable ?? []} />}
            {asks.length > 0 && (
              <Section title="Waiting for you" count={asks.length}>
                <ul className="divide-y rounded-lg border bg-card">
                  {asks.map((t) => (
                    <ToolRow key={t.tool} t={t} />
                  ))}
                </ul>
              </Section>
            )}
            {trusted.length > 0 && (
              <Section title="Trusted workspace checks" count={trusted.length}>
                <ul className="divide-y rounded-lg border bg-card">
                  {trusted.map((t) => (
                    <ToolRow key={t.tool} t={t} />
                  ))}
                </ul>
              </Section>
            )}
            {(d.calibration?.length ?? 0) > 0 && <CalibrationSection rows={d.calibration ?? []} />}
            <Section title="Built into the app" count={d.checks.length}>
              <p className="pb-2 text-xs text-muted-foreground">
                {d.checks.every((c) => c.ok)
                  ? "Each one tests itself on examples with known faults before its verdicts count, and all of them pass."
                  : `${d.checks.filter((c) => !c.ok).length} fail their own self-test, so their verdicts don't count. Update the app.`}
              </p>
              <ul className="divide-y rounded-lg border bg-card">
                {d.checks.map((c) => (
                  <li key={c.id} className="grid grid-cols-[1fr_auto] items-center gap-3 px-4 py-2">
                    <span className="text-sm">{c.rule}</span>
                    <span className={cn("text-xs", c.ok ? "text-muted-foreground" : "text-danger-text")}>{c.ok ? "Self-test passes" : "Self-test fails"}</span>
                  </li>
                ))}
              </ul>
            </Section>
          </>
        )}

        {d && tab === "gates" && (
          <Section title="Agent gates" count={d.surfaces.length}>
            <p className="pb-2 text-sm text-muted-foreground">
              A gate is what stops an agent from calling its work done until the harness passes, so you don't have to check behind it. Here's what each agent
              app does.
            </p>
            <ul className="divide-y rounded-lg border bg-card">
              {d.surfaces.map((s) => (
                <li key={s.surface} className="flex flex-col gap-1 px-4 py-2">
                  <span className="flex items-center gap-2">
                    <span className="text-sm">{gateSentence(s.label || s.surface, s.can_block)}</span>
                  </span>
                  {s.note && (
                    <details className="text-xs text-muted-foreground">
                      <summary className="w-fit cursor-pointer rounded-sm outline-none focus-visible:ring-2 focus-visible:ring-ring">How</summary>
                      <p className="pt-1">{s.note}</p>
                    </details>
                  )}
                </li>
              ))}
            </ul>
          </Section>
        )}
      </div>
    </Page>
  );
}

/** How a criterion is decided, in words, for a row's meta (Y-16). */
function decidedWords(c: HarnessCriterion): string {
  if (c.class === "measured") return c.built ? `Measured by ${c.check}` : "Decided by you until its check is built";
  if (c.class === "judged") return c.counts ? "Judged" : "Judged // not counted";
  if (c.class === "person") return "Decided by you";
  return `Not bound yet // ${c.check}`;
}

/**
 * One harness beside the list (drawn: Desktop / 07 `43:2782`; Y-16): its source, whether a review
 * approved it, how much of its guidance this workspace supplies, and its criteria. The drawn rule
 * toggles are not built: `harness_decide` records one run's verdict and cannot switch a rule (app
 * spec gap 9), so each criterion is a read-only row that says who decides it.
 */
function HarnessDetail({ h }: { h: HarnessRow }) {
  const frame = useAppFrame();
  const size = frame.phone ? "stacked" : "default";
  const s = supplyNote(h);
  const yours = h.criteria.filter((c) => c.class === "person" || (c.class === "measured" && !c.built)).length;
  const file = h.source !== "the library" ? h.source : undefined;
  return (
    <DetailColumn
      overline={`Harness // ${h.domain} // v${h.version}`}
      title={h.title}
      status={h.reviewed ? undefined : <Badge tone="critical">Not reviewed</Badge>}
      link={{ to: "/harnesses", search: { harness: h.id } }}
    >
      <div className="flex flex-col gap-8">
        {!h.reviewed && (
          <Banner tone="critical" size="compact" title="Not reviewed" body="This copy's hash isn't one a review approved, so the gate refuses it. Change a harness through a proposal." />
        )}
        <div className="flex flex-col">
          <FieldRow size={size} label="Defined in" action={file ? <FieldRowAction href={hrefTo("/library", { file })}>Open</FieldRowAction> : undefined}>
            {h.source}
          </FieldRow>
          <FieldRow size={size} label="Reviewed">{h.reviewed ? "Yes" : "Not reviewed"}</FieldRow>
          <FieldRow size={size} label="Supplied">
            <FieldRowValue truncate="wrap">{s.pct >= 100 ? `${s.pct}%` : `${s.pct}% // missing for ${s.missing.join(", ") || "some criteria"}`}</FieldRowValue>
          </FieldRow>
          <FieldRow size={size} label="Decided by you">{yours ? `${formatNavCount(yours)} of ${formatNavCount(h.criteria.length)} criteria` : "All checked automatically"}</FieldRow>
        </div>
        <section aria-labelledby="harness-criteria" className="flex flex-col">
          <SectionHeader id="harness-criteria" title="Criteria" count={h.criteria.length} />
          <ol className="flex flex-col">
            {h.criteria.map((c) => (
              <ListRow
                key={c.id}
                render={<li />}
                index={LEVEL[c.level]}
                title={c.statement}
                meta={[c.id, decidedWords(c)].join(" // ")}
                metaStyle="label"
                detail={c.gaps.length ? `Less guidance here: ${c.gaps.join(", ")}` : undefined}
              />
            ))}
          </ol>
        </section>
      </div>
    </DetailColumn>
  );
}

/** Harnesses' views: the list (drawn), then runs, checkers and gates (Y-16 words). */
function useHarnessViews() {
  const q = useQuery(harnessesQuery);
  return [
    { id: "harnesses" as const, label: "Harnesses" },
    { id: "runs" as const, label: "Runs", count: q.data?.runs.length },
    { id: "checkers" as const, label: "Checkers" },
    { id: "gates" as const, label: "Gates" },
  ];
}

/**
 * The drawn list (Mobile / 10, Desktop / 07): the changes agents proposed first, each opening its
 * review, then the active harnesses; the chosen one beside the list, pushed on a phone. Rule
 * toggles are left out: whether a criterion can be switched off from the app is not confirmed
 * (app spec gap 9), so the criteria show read-only with who decides each.
 */
function HarnessesList({ harnesses, selected, run, named, notices, waitingIn, onPick, onBack }: {
  harnesses: ReturnType<typeof useQuery<Harnesses>>;
  selected?: HarnessRow;
  /** A run the address names (a run held for a person's call): it stands in the detail. */
  run?: React.ReactNode;
  named: boolean;
  notices: React.ReactNode;
  /** The projects (and the Workspace entry) where decisions wait, one row each. */
  waitingIn: { path: string; title: string; count: number }[];
  onPick: (id: string) => void;
  onBack: () => void;
}) {
  const frame = useAppFrame();
  const d = harnesses.data;
  const views = useHarnessViews();
  const proposed = (d?.proposals ?? []).filter((p) => p.state === "proposed");
  const blockHere = useBlockInHead();
  // Beside the list the first harness shows until you pick another.
  const open = selected ?? (frame.split ? d?.harnesses[0] : undefined);
  const list = (
    <>
      <PlaceHead
        overline={d ? `Harnesses // ${formatNavCount(d.harnesses.length)}${proposed.length ? ` // ${formatNavCount(proposed.length)} proposed` : ""}` : "Harnesses"}
        title="Harnesses"
        count={d ? d.harnesses.length : undefined}
        waiting={blockHere}
        below={<ViewsRow label="Harnesses' views" views={views} clears={["harness", "run", "proposal"]} />}
      />
      {notices}
      {waitingIn.length > 0 && (
        <ul aria-label="Where decisions wait" className="flex flex-col pb-6">
          {waitingIn.map((p) => (
            <ListRow key={p.path} render={<li />} title={p.title} meta={`${formatNavCount(p.count)} waiting`} metaStyle="label" mainRender={<Link to="/projects" search={{ project: p.path }} />} />
          ))}
        </ul>
      )}
      <ListRead name="Harnesses" loadingLabel="Reading the harnesses" read={harnesses} empty={!!d && d.harnesses.length === 0 && proposed.length === 0} emptyWords={{ title: "No harnesses in this workspace." }} failedTitle="Couldn't read the harnesses">
        <div className="flex flex-col gap-8 pb-8">
          {proposed.length > 0 && (
            <section aria-labelledby="harnesses-proposed" className="flex flex-col">
              <AppFrameInset><SectionHeader id="harnesses-proposed" title="Proposed by agents" count={proposed.length} /></AppFrameInset>
              <ul className="flex flex-col">
                {proposed.map((p) => (
                  <ListRow
                    key={p.id}
                    render={<li />}
                    title={<TruncatedText lines={2}>{p.title}</TruncatedText>}
                    meta={<ClockTime at={p.created} />}
                    metaStyle="label"
                    status="Review"
                    mainRender={<Link to="/harnesses" search={{ tab: "review", proposal: p.id }} />}
                  />
                ))}
              </ul>
            </section>
          )}
          {d && d.harnesses.length > 0 && (
            <section aria-labelledby="harnesses-active" className="flex flex-col">
              <AppFrameInset><SectionHeader id="harnesses-active" title="Active" count={d.harnesses.length} /></AppFrameInset>
              <ul className="flex flex-col">
                {d.harnesses.map((h) => (
                  <ListRow
                    key={h.id}
                    render={<li />}
                    title={<TruncatedText lines={2}>{h.title}</TruncatedText>}
                    meta={`${h.id} // ${formatNavCount(h.criteria.length)} criteria // v${h.version}`}
                    metaStyle="label"
                    status={h.reviewed ? undefined : "Not reviewed"}
                    selected={frame.split && open?.id === h.id}
                    onClick={() => onPick(h.id)}
                  />
                ))}
              </ul>
            </section>
          )}
        </div>
      </ListRead>
    </>
  );
  return (
    <ListDetail
      label="Harnesses"
      thing="a harness"
      list={list}
      // A run the address names still opens its sheet in the column (DetailSheet reads the column it is in).
      detail={run ? run : open ? <HarnessDetail key={open.id} h={open} /> : <AppFrameInset><NothingChosen section="Harnesses" thing="a harness" /></AppFrameInset>}
      open={named}
      onBack={onBack}
    />
  );
}
