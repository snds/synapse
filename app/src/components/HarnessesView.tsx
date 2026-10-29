import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link, useNavigate, useSearch } from "@tanstack/react-router";
import { Badge, Button, Icon, Tabs, TabsList, TabsTrigger, cn } from "@unicron/ui";
import { toast } from "sonner";
import { DetailSheet, Fact, SheetSection } from "@/components/DetailSheet";
import { Page, PaneBar, SampleTag } from "@/components/Page";
import { api, SOURCE } from "@/lib/engine";
import { useState } from "react";
import { harnessesQuery, verdictWords, type HarnessCriterion, type HarnessRow, type RunRow, type WorkspaceCheck } from "@/lib/harnesses";
import { needsYou, nothingWaits, supplyNote, waitingOnYou } from "@/lib/harness-summary";
import { Term } from "@/components/Term";

/** A result's color: pass reads as success, fail as danger, anything waiting as a warning. */
function tone(result: string): string {
  if (result === "pass") return "text-success-text";
  if (result === "fail") return "text-danger-text";
  if (result === "blocked" || result === "unknown") return "text-warning-text";
  return "text-muted-foreground";
}

const LEVEL: Record<HarnessCriterion["level"], string> = { must: "Must", "must-not": "Must not", should: "Should" };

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
                <Icon name="gpp_bad" /> This copy's hash isn't one a review approved, so the gate refuses it. Change a harness through a proposal.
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
function RunSheet({ r, h, onClose }: { r?: RunRow; h?: HarnessRow; onClose: () => void }) {
  const queries = useQueryClient();
  const decide = useMutation({
    mutationFn: (v: { criterion: string; result: "pass" | "fail" }) => api("harness_decide", { run: r?.run, ...v }),
    onSuccess: (_, v) => {
      void queries.invalidateQueries({ queryKey: ["harnesses"] });
      toast(`Recorded ${v.criterion} as ${v.result}. It counts the next time the run is gated.`);
    },
    onError: (e) => toast.error(`Not recorded: ${String(e)}`),
  });
  return (
    <DetailSheet
      open={!!r}
      onClose={onClose}
      kind="Run"
      title={r && verdictWords(r)}
      description={
        r && (
          <>
            {r.harness} · {r.task || <span className="italic">no task given</span>} · <Term id="attempt">attempt</Term> {r.attempts} ·{" "}
            <Term id={r.mode === "ship" ? "ship-mode" : "explore-mode"} />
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
                        <Icon name="check" /> It meets this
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
          {/* "Your decision" already says what a person-held run needs; the gate's own note is for other holds. */}
          {r.blocked?.note && !(r.blocked.reason === "needs-person" && waitingOnYou(r).length > 0) && (
            <SheetSection title="Why it's blocked" defaultOpen>
              <p className="text-sm">{r.blocked.note}</p>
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
                      <span className={tone(c.result)}>{c.result}</span>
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
                    {c.note && <span className="text-xs text-muted-foreground">{c.note}</span>}
                    {decided && (
                      <span className="text-xs text-muted-foreground">
                        Decided {decided.result} by the {decided.by}
                      </span>
                    )}
                  </li>
                );
              })}
            </ul>
          </SheetSection>
          {r.proposals.length > 0 && (
            <SheetSection title="Proposals filed in this run" count={r.proposals.length}>
              <p className="text-xs text-muted-foreground">A proposal never changes this run's verdict.</p>
              <ul className="flex flex-col gap-1">
                {r.proposals.map((p) => (
                  <li key={p}>
                    <Link to="/health" search={{ tab: "fixes", fix: p }} className="font-mono text-xs underline">
                      {p}
                    </Link>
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
function ToolRow({ t }: { t: WorkspaceCheck }) {
  const queries = useQueryClient();
  const [confirming, setConfirming] = useState(false);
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
          <span className="block text-xs text-muted-foreground">{t.why}</span>
        </span>
        {t.trusted ? (
          // Withdrawing only tightens the gate, so it needs no confirmation (D144).
          <Button variant="ghost" disabled={revoke.isPending} onClick={() => revoke.mutate()}>
            Revoke
          </Button>
        ) : unchecked ? (
          <Button variant="outline" disabled={check.isPending} onClick={() => check.mutate()}>
            <Icon name="verified_user" /> {check.isPending ? "Checking…" : "Check now"}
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
        <div className="flex flex-col gap-2 rounded-md bg-muted px-3 py-2 text-sm">
          <p>
            {t.tool} would decide {t.implements.length === 1 ? "a check" : `${t.implements.length} checks`} for every harness here, and no merge vouches for this
            version. Approve it only if you know what changed in it.
          </p>
          <div className="flex gap-2">
            <Button variant="outline" onClick={() => setConfirming(false)}>Cancel</Button>
            <Button disabled={trust.isPending} onClick={() => trust.mutate()}>
              Approve
            </Button>
          </div>
        </div>
      )}
    </li>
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
    on ? "bg-accent text-accent-foreground" : "hover:bg-muted/60",
  );

type HarnessTab = "runs" | "checks" | "gates";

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
export function HarnessesView() {
  const search = useSearch({ from: "/harnesses" });
  const navigate = useNavigate({ from: "/harnesses" });
  const go = useNavigate();
  const q = useQuery(harnessesQuery);
  const d = q.data;
  const harness = d?.harnesses.find((h) => h.id === search.harness);
  const run = d?.runs.find((r) => r.run === search.run);
  const tab = search.tab;
  const set = (s: { harness?: string; run?: string }) => void navigate({ search: (prev) => ({ ...prev, harness: s.harness, run: s.run }) });
  const show = (t?: HarnessTab) => void navigate({ search: { tab: t }, replace: true });
  const you = d && needsYou(d);
  const asks = d?.tools.filter((t) => !t.trusted) ?? [];
  const trusted = d?.tools.filter((t) => t.trusted) ?? [];
  return (
    <Page place="harnesses">
      <HarnessSheet h={harness} onClose={() => set({})} />
      <RunSheet r={run} h={d?.harnesses.find((x) => x.id === run?.harness)} onClose={() => set({})} />
      <PaneBar className="items-stretch gap-3 px-6">
        <Tabs value={tab ?? "overview"} onValueChange={(v) => show(v === "runs" || v === "checks" || v === "gates" ? v : undefined)}>
          <TabsList variant="line" size="fill">
            <TabsTrigger value="overview">Overview</TabsTrigger>
            <TabsTrigger value="runs">
              Recent runs <span className="tabular-nums">{d?.runs.length ?? ""}</span>
            </TabsTrigger>
            <TabsTrigger value="checks">Checks</TabsTrigger>
            <TabsTrigger value="gates">Agent gates</TabsTrigger>
          </TabsList>
        </Tabs>
        <div className="flex-1" />
        {SOURCE === "sample" && <span className="self-center"><SampleTag /></span>}
      </PaneBar>
      <div className="mx-auto flex w-full max-w-5xl flex-col gap-6 p-6">
        {q.error && <p className="text-sm text-danger-text">Couldn't read the harnesses: {String(q.error)}</p>}
        {d && you && !tab && (
          <>
            {!nothingWaits(you) && (
              <Section title="Needs you" count={you.decisions.length + you.untrusted.length + you.proposals + (you.brokenChecks > 0 ? 1 : 0)}>
                <ul className="divide-y rounded-lg border bg-card">
                  {you.decisions.map(({ run: r, criteria }) => (
                    <li key={r.run}>
                      <button type="button" onClick={() => set({ run: r.run })} className={cn(rowClass(run?.run === r.run), "grid-cols-[auto_1fr_auto]")}>
                        <Icon name="gavel" />
                        <span className="flex min-w-0 flex-col">
                          <span className={cn("truncate text-sm", !r.task && "italic")}>{r.task || "A run with no task given"}</span>
                          <span className="truncate text-xs text-muted-foreground">
                            {criteria.length === 1 ? "1 decision waits for you" : `${criteria.length} decisions wait for you`} · {r.harness} ·{" "}
                            {new Date(r.at).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" })}
                          </span>
                        </span>
                        <span className="text-xs text-muted-foreground">Open</span>
                      </button>
                    </li>
                  ))}
                  {you.untrusted.length > 0 && (
                    <li>
                      <button type="button" onClick={() => show("checks")} className={cn(rowClass(false), "grid-cols-[auto_1fr_auto]")}>
                        <Icon name="verified_user" />
                        <span className="text-sm">
                          {you.untrusted.length === 1 ? `${you.untrusted[0]} needs` : `${you.untrusted.length} checks need`} you before{" "}
                          {you.untrusted.length === 1 ? "its" : "their"} verdicts count
                        </span>
                        <span className="text-xs text-muted-foreground">Checks</span>
                      </button>
                    </li>
                  )}
                  {you.proposals > 0 && (
                    <li>
                      <button type="button" onClick={() => void go({ to: "/health", search: { tab: "fixes" } })} className={cn(rowClass(false), "grid-cols-[auto_1fr_auto]")}>
                        <Icon name="rule" />
                        <span className="text-sm">
                          {you.proposals} harness {you.proposals === 1 ? "change waits" : "changes wait"} for your review
                        </span>
                        <span className="text-xs text-muted-foreground">Review</span>
                      </button>
                    </li>
                  )}
                  {you.brokenChecks > 0 && (
                    <li className="flex items-center gap-3 px-4 py-2 text-sm text-danger-text">
                      <Icon name="error" />
                      <span className="flex-1">
                        {you.brokenChecks} built-in {you.brokenChecks === 1 ? "check fails" : "checks fail"} {you.brokenChecks === 1 ? "its" : "their"} own self-test, so{" "}
                        {you.brokenChecks === 1 ? "its" : "their"} verdicts can't be trusted. Update the app.
                      </span>
                    </li>
                  )}
                </ul>
              </Section>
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
                {d.runs.map((r) => (
                  <li key={r.run}>
                    <button type="button" aria-current={run?.run === r.run ? "true" : undefined} onClick={() => set({ run: r.run })} className={cn(rowClass(run?.run === r.run), "grid-cols-[1fr_auto_auto]")}>
                      <span className="flex min-w-0 flex-col">
                        <span className={cn("truncate text-sm", !r.task && "italic text-muted-foreground")}>{r.task || "No task given"}</span>
                        <span className="truncate text-xs text-muted-foreground">
                          {r.harness} · {new Date(r.at).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" })}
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

        {d && tab === "checks" && (
          <>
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
