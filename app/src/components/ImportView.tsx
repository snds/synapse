import { useState } from "react";
import { counted } from "@/lib/remedy";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Button, Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, Empty, EmptyDescription, EmptyHeader,
  EmptyMedia, EmptyTitle, Icon, type IconName, Input, Label, NativeSelect, NativeSelectOption, Spinner, Textarea, ToggleGroup,
  ToggleGroupItem, cn,
} from "@unicron/ui";
import { useNavigate, useSearch } from "@tanstack/react-router";
import { toast } from "@unicron/ui";
import { DetailSheet, Fact, MoreList, SheetSection } from "@/components/DetailSheet";
import { Page, PaneBar, SampleTag } from "@/components/Page";
import { RunBadge, SeverityBadge, type RunState } from "@/components/Status";
import { SeverityMark as SeverityIcon } from "@/shared/severity";
import { api, importFindingsQuery, importsQuery, SOURCE } from "@/lib/engine";
import {
  decisionOf, dollars, filterFindings, folderName, progress, STATE_WORDS, steps, tokens,
  type Decision, type Finding, type Findings, type Gate, type ImportInfo, type ReviewFilter, type Step,
} from "@/lib/imports";
import { ago } from "@/lib/resume";
import { Scorecards } from "@/places/workspaces/Scorecards";
import type { Severity } from "@/mock/data";

/**
 * Import as a new workspace (Stage 3 item 6, journey 3). Five steps, top to bottom: a read-only
 * snapshot and its inventory, the pre-pass, the deep scan (only after you confirm its cost), your
 * review of what it found, then a new workspace written into a folder you pick and scored against
 * the snapshot. The original is never written.
 */
export function ImportView() {
  const { id, finding, filter, new: fresh } = useSearch({ from: "/import" });
  const navigate = useNavigate({ from: "/import" });
  const list = useQuery(importsQuery);
  // "New import" opens from its button, or from an address that asks for it (`new=1`).
  const [pressed, setStarting] = useState(false);
  const starting = pressed || !!fresh;
  const all = list.data ?? [];
  const current = all.find((i) => i.id === id) ?? all[0];
  const findings = useQuery({ ...importFindingsQuery(current?.id ?? ""), enabled: !!current && (current.state === "scanned" || current.state === "written") });
  const chosen = findings.data?.findings.find((f) => f.id === finding);
  const pick = (next: string) => navigate({ search: { id: next }, replace: true });

  return (
    <Page place="import">
      {current && (
        <FindingSheet
          importId={current.id}
          finding={chosen}
          decision={chosen ? findings.data?.review[chosen.id] : undefined}
          onClose={() => navigate({ search: (prev) => ({ ...prev, finding: undefined }), replace: true })}
        />
      )}
      <PaneBar className="gap-3 px-6">
        {all.length > 0 && (
          <div className="w-80">
            <NativeSelect aria-label="Import" value={current?.id ?? ""} onChange={(e) => pick(e.target.value)}>
              {all.map((i) => (
                <NativeSelectOption key={i.id} value={i.id}>
                  {i.name} · {STATE_WORDS[i.state]} · {ago(i.created)}
                </NativeSelectOption>
              ))}
            </NativeSelect>
          </div>
        )}
        <div className="flex-1" />
        {SOURCE === "sample" && <SampleTag />}
        <Button variant="outline" onClick={() => setStarting(true)}>
          <Icon name="download" /> New import…
        </Button>
      </PaneBar>
      {list.isPending ? (
        <Notice icon="hourglass" title="Reading the imports…" />
      ) : list.isError ? (
        <Notice icon="warning" title="Couldn't read the imports">
          <EmptyDescription>{String(list.error)}</EmptyDescription>
        </Notice>
      ) : !current ? (
        <Notice icon="download" title="Import a workspace as a new one">
          <EmptyDescription>
            Pick a folder: an Obsidian vault, an AGENTS.md repo, Cursor rules, a Claude Code skills folder, or a workspace like this one. The app takes a
            read-only snapshot, reads it, scans it with read-only agents once you confirm the cost, and writes a new workspace beside it after your review.
            The original is never written.
          </EmptyDescription>
          <Button onClick={() => setStarting(true)}>
            <Icon name="download" /> Choose a folder…
          </Button>
        </Notice>
      ) : (
        <ImportSteps
          info={current}
          findings={findings.data}
          filter={filter ?? "all"}
          onFilter={(f) => navigate({ search: (prev) => ({ ...prev, filter: f === "all" ? undefined : f }), replace: true })}
          onOpen={(f) => navigate({ search: (prev) => ({ ...prev, finding: f }), replace: true })}
          selected={chosen?.id}
        >
          {/* Every write's scorecard, under the import's own steps (they were a view of Checks until 2026-11). */}
          <Scorecards />
        </ImportSteps>
      )}
      <NewImport
        open={starting}
        onClose={() => {
          setStarting(false);
          if (fresh) void navigate({ search: (prev) => ({ ...prev, new: undefined }), replace: true });
        }}
        onStarted={(i) => pick(i.id)}
      />
    </Page>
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

const STEP_ICON: Record<Step["status"], IconName> = { done: "checkmark--filled", current: "radio-button--checked", later: "radio-button", failed: "warning--filled" };

/** The five steps as a row of words, so where an import stands reads at a glance. */
function StepRow({ info }: { info: ImportInfo }) {
  return (
    <ol className="flex flex-wrap items-center gap-x-5 gap-y-2 text-sm" aria-label="Steps">
      {steps(info).map((s) => (
        <li
          key={s.id}
          aria-current={s.status === "current" ? "step" : undefined}
          className={cn(
            "flex items-center gap-1.5",
            s.status === "done" && "text-positive-text",
            s.status === "current" && "font-medium",
            s.status === "later" && "text-muted-foreground",
            s.status === "failed" && "text-danger-text",
          )}
        >
          <Icon name={STEP_ICON[s.status]} />
          {s.label}
          <span className="sr-only">: {s.status === "done" ? "done" : s.status === "current" ? "now" : s.status === "failed" ? "stopped" : "to come"}</span>
        </li>
      ))}
    </ol>
  );
}

function Section({ id, title, status, children }: { id: string; title: string; status: Step["status"]; children: React.ReactNode }) {
  return (
    <section aria-labelledby={`import-${id}`} className={cn("flex flex-col gap-3 border-b px-6 py-5", status === "later" && "text-muted-foreground")}>
      <h2 id={`import-${id}`} className="text-sm font-semibold">
        {title}
      </h2>
      {children}
    </section>
  );
}

const pct = (x: number) => `${(x * 100).toFixed(1)}%`;

function ImportSteps({ info, findings, filter, onFilter, onOpen, selected, children }: {
  info: ImportInfo;
  findings?: Findings;
  filter: ReviewFilter;
  onFilter: (f: ReviewFilter) => void;
  onOpen: (id: string) => void;
  selected?: string;
  /** What follows the steps in the same scroll: the scorecards. */
  children?: React.ReactNode;
}) {
  const st = Object.fromEntries(steps(info).map((s) => [s.id, s.status])) as Record<Step["id"], Step["status"]>;
  return (
    <div className="min-h-0 flex-1 overflow-y-auto">
      <div className="flex flex-col gap-3 border-b px-6 py-4">
        <div className="flex min-w-0 flex-wrap items-baseline gap-x-3 gap-y-1">
          <p className="text-base font-semibold">{info.name}</p>
          <p className="selectable truncate font-mono text-xs text-muted-foreground">{info.source}</p>
        </div>
        <StepRow info={info} />
        {info.state === "failed" && info.error && <p className="text-sm text-danger-text" role="alert">It stopped: {info.error}</p>}
      </div>

      <Section id="snapshot" title="1. Snapshot and inventory" status={st.snapshot}>
        {info.state === "preparing" ? (
          <p className="flex items-center gap-2 text-sm">
            <Spinner /> Taking a read-only snapshot and reading it. A large workspace takes a minute.
          </p>
        ) : info.snapshot && info.inventory ? (
          <dl className="grid grid-cols-[repeat(auto-fill,minmax(13rem,1fr))] gap-4">
            <Fact label="Snapshot">
              {info.snapshot.files.toLocaleString()} files, {info.snapshot.markdown_files.toLocaleString()} markdown
              {info.snapshot.links > 0 && `, ${info.snapshot.links} links`}
              <span className="block text-xs text-muted-foreground">
                {info.snapshot.commit ? `at commit ${info.snapshot.commit.slice(0, 7)}` : "copied (not a git workspace)"}
                {info.snapshot.uncommitted_left_out && "; changes not yet committed were left out"}
                {!!info.snapshot.ignored_left_out && `; ${info.snapshot.ignored_left_out.toLocaleString()} ${info.snapshot.ignored_left_out === 1 ? "file" : "files"} its .gitignore keeps local were left out, so they're never scanned`}
              </span>
            </Fact>
            <Fact label="Format">
              {info.dialect?.dialect ?? "unknown"}
              {info.dialect && info.dialect.evidence.length > 0 && (
                <span className="block font-mono text-xs text-muted-foreground">{info.dialect.evidence.join(", ")}</span>
              )}
            </Fact>
            <Fact label="Accounted for">
              {pct(info.inventory.accounted)}
              <span className="block text-xs text-muted-foreground">
                {pct(info.inventory.mapped)} typed, {info.inventory.excluded.toLocaleString()} excluded, {info.inventory.unknown.toLocaleString()} unknown
              </span>
            </Fact>
          </dl>
        ) : (
          <p className="text-sm">Not read yet.</p>
        )}
      </Section>

      <Section id="prepass" title="2. Pre-pass" status={st.prepass}>
        {info.prepass ? <Prepass p={info.prepass} /> : <p className="text-sm">The files to read, the rule checks and how skills are reached come after the snapshot.</p>}
      </Section>

      <Section id="scan" title="3. Deep scan" status={st.scan}>
        <Scan info={info} />
      </Section>

      <Section id="review" title="4. Review" status={st.review}>
        {findings ? (
          <>
            <Review importId={info.id} findings={findings} filter={filter} onFilter={onFilter} onOpen={onOpen} selected={selected} />
            <FixBack info={info} accepted={Object.values(findings.review).filter((d) => d.decision !== "reject").length} />
          </>
        ) : (
          <p className="text-sm">What the scan finds comes here, each one to accept, edit or reject. You can also write a plain copy without a scan.</p>
        )}
      </Section>

      <Section id="write" title="5. Write and score" status={st.write}>
        <Write info={info} />
      </Section>
      {children}
    </div>
  );
}

function Prepass({ p }: { p: NonNullable<ImportInfo["prepass"]> }) {
  const r = p.reach;
  const skills = r.routed + r.described + r.applied + r.invoked + r.bundled + r.named + r.unreachable.length;
  const reached = r.has_router
    ? `${r.routed} routed, ${r.bundled} in a hub's bundle, ${r.named} named by a reached skill`
    : `no router of its own: ${r.described} picked by description, ${r.applied} applied by the tool, ${r.invoked} commands`;
  return (
    <dl className="grid grid-cols-[repeat(auto-fill,minmax(13rem,1fr))] gap-4">
      <Fact label="To read deeply">
        {p.deep.toLocaleString()} files
        <span className="block text-xs text-muted-foreground">{p.inventory_only.toLocaleString()} more counted, opened only to judge something</span>
      </Fact>
      <Fact label="Skills">
        {skills === 0 ? "None" : r.unreachable.length === 0 ? `All ${skills.toLocaleString()} reachable` : `${r.unreachable.length} of ${skills.toLocaleString()} unreachable`}
        {skills > 0 && <span className="block text-xs text-muted-foreground">{reached}</span>}
      </Fact>
      <Fact label="Routing">
        {p.baseline_requests > 0 ? `${p.baseline_requests.toLocaleString()} requests recorded, ${p.baseline_stable ? "the same both times" : "NOT the same twice"}` : "Nothing to record: no router"}
        {p.foundations_late > 0 && <span className="block text-xs text-muted-foreground">{p.foundations_late} load a foundation after another skill</span>}
      </Fact>
      <Fact label="Rule checks">
        {p.rule_findings.length === 0 ? (
          "Nothing found"
        ) : (
          <span className="flex flex-col gap-1">
            {p.rule_findings.map((x) => (
              <span key={x.check} className="flex items-center gap-2">
                <SeverityBadge severity={x.severity as Severity} count={x.count} />
                <span className="truncate font-mono text-xs">{x.check}</span>
              </span>
            ))}
          </span>
        )}
      </Fact>
    </dl>
  );
}

const PASS_STATE: Record<string, { state: RunState; label: string }> = {
  waiting: { state: "never", label: "Waiting" },
  running: { state: "running", label: "Reading" },
  complete: { state: "passed", label: "Complete" },
  incomplete: { state: "failed", label: "Incomplete" },
  failed: { state: "failed", label: "Failed" },
  "not-run": { state: "never", label: "Not run" },
};

function Scan({ info }: { info: ImportInfo }) {
  const [asking, setAsking] = useState(false);
  const e = info.estimate;
  if (!e) return <p className="text-sm">Its cost is worked out after the pre-pass.</p>;
  const prog = progress(info);
  return (
    <>
      {info.state === "ready" && (
        <div className="flex flex-wrap items-center gap-3">
          <p className="text-sm">
            {e.passes} {e.passes === 1 ? "pass" : "passes"} over {e.files.toLocaleString()} files, about {tokens(e.tokens)}. Each pass is Claude Code with read
            tools only, in its own empty folder.
          </p>
          <Button onClick={() => setAsking(true)}>
            <Icon name="search--locate" /> Start the scan…
          </Button>
        </div>
      )}
      {(info.state === "scanning" || info.state === "scanned" || info.state === "written" || (info.state === "failed" && prog.ended > 0)) && (
        <>
          <p className="text-sm" aria-live="polite">
            {info.state === "scanning" ? `${prog.ended} of ${prog.total} passes done` : `${info.summary?.passes_complete.length ?? 0} of ${prog.total} passes complete`}
            {prog.cost > 0 && (info.state === "scanning" ? `, ${dollars(prog.cost)} so far` : `, ${dollars(prog.cost)} in all`)}
            {info.summary && `. ${info.summary.covered.toLocaleString()} of ${info.summary.assigned.toLocaleString()} files covered, ${info.summary.findings} findings.`}
          </p>
          {info.gate && <p className="text-xs text-muted-foreground">The summary for sharing: {info.gate}. Raw findings stay on this computer, in the app's data folder.</p>}
          <ul className="divide-y rounded-md border" aria-label="Passes">
            {info.passes.map((p) => {
              const s = PASS_STATE[p.state] ?? PASS_STATE.waiting;
              return (
                <li key={p.pass} className="grid grid-cols-[7rem_minmax(0,1fr)_auto] items-center gap-3 px-3 py-2">
                  <RunBadge state={s.state} label={s.label} />
                  <span className="min-w-0">
                    <span className="block truncate text-sm">{p.label}</span>
                    <span className="block truncate text-xs text-muted-foreground">
                      {p.pass} · {counted(p.files, "file")}{p.reason && ` · ${p.reason}`}
                    </span>
                  </span>
                  <span className="text-xs tabular-nums text-muted-foreground">{dollars(p.cost_usd)}</span>
                </li>
              );
            })}
          </ul>
        </>
      )}
      <ConfirmScan info={info} open={asking} onClose={() => setAsking(false)} />
    </>
  );
}

/** The scan's cost, said before it runs (U8): it starts only from here, with the numbers shown. */
function ConfirmScan({ info, open, onClose }: { info: ImportInfo; open: boolean; onClose: () => void }) {
  const queries = useQueryClient();
  const [budget, setBudget] = useState("10");
  const [total, setTotal] = useState("");
  const e = info.estimate;
  const start = useMutation({
    mutationFn: () =>
      api<ImportInfo>("import_scan", { id: info.id, confirm_tokens: e?.tokens, budget_usd: Number(budget) || 10, total_usd: total ? Number(total) : undefined }),
    onSuccess: () => {
      void queries.invalidateQueries({ queryKey: ["imports"] });
      toast("The scan started. Each pass shows here as it ends.");
      onClose();
    },
    onError: (err) => toast.error(`The scan didn't start: ${String(err)}`),
  });
  if (!e) return null;
  return (
    <Dialog open={open} onOpenChange={(next) => !next && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Scan {info.name}?</DialogTitle>
          <DialogDescription>
            {e.passes} Claude Code {e.passes === 1 ? "pass" : "passes"} over {e.files.toLocaleString()} files: about {tokens(e.tokens)} of your Claude use. Each pass
            reads the snapshot with Read, Grep and Glob only, and nothing it reads can make it run or fetch anything.
          </DialogDescription>
        </DialogHeader>
        <div className="grid gap-3 sm:grid-cols-2">
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="scan-budget">Stop each pass at ($)</Label>
            <Input id="scan-budget" inputMode="decimal" value={budget} onChange={(ev) => setBudget(ev.target.value)} />
          </div>
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="scan-total">Stop starting passes at ($, optional)</Label>
            <Input id="scan-total" inputMode="decimal" value={total} onChange={(ev) => setTotal(ev.target.value)} placeholder="No cap" />
          </div>
        </div>
        <DialogFooter>
          <Button variant="outline" onClick={onClose}>Cancel</Button>
          <Button disabled={start.isPending} onClick={() => start.mutate()}>
            {start.isPending ? <Spinner /> : <Icon name="search--locate" />} Start the scan
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

const FILTERS: { id: ReviewFilter; label: string }[] = [
  { id: "all", label: "All" },
  { id: "waiting", label: "Waiting" },
  { id: "accept", label: "Accepted" },
  { id: "edit", label: "Edited" },
  { id: "reject", label: "Rejected" },
];

const DECISION_WORD: Record<ReturnType<typeof decisionOf>, string> = { waiting: "Waiting", accept: "Accepted", edit: "Edited", reject: "Rejected" };

function Review({ findings, filter, onFilter, onOpen, selected }: {
  importId: string;
  findings: Findings;
  filter: ReviewFilter;
  onFilter: (f: ReviewFilter) => void;
  onOpen: (id: string) => void;
  selected?: string;
}) {
  const rows = filterFindings(findings.findings, findings.review, filter);
  const counts = (f: ReviewFilter) => filterFindings(findings.findings, findings.review, f).length;
  const domains = Object.entries(findings.synthesis?.domains ?? {});
  return (
    <>
      {domains.length > 0 && (
        <dl className="grid grid-cols-[repeat(auto-fill,minmax(16rem,1fr))] gap-4">
          {domains.map(([name, d]) => (
            <Fact key={name} label={`Domain: ${name}`}>
              {d.areas.map((a) => a.title ?? a.id).join(", ") || "no areas named"}
              {d.merges.length > 0 && <span className="block text-xs text-muted-foreground">To decide: {d.merges.join("; ")}</span>}
            </Fact>
          ))}
          <Fact label="Across the workspace">
            {findings.synthesis?.decisions.length ?? 0} to decide, {findings.synthesis?.spans_packets.length ?? 0} between areas
          </Fact>
        </dl>
      )}
      <ToggleGroup spacing={0}
        variant="outline"
        aria-label="Show findings"
        value={[filter]}
        onValueChange={(v: string[]) => onFilter((v.find((x) => x !== filter) ?? "all") as ReviewFilter)}
      >
        {FILTERS.map((f) => (
          <ToggleGroupItem key={f.id} value={f.id}>
            {f.label} <span className="tabular-nums">{counts(f.id)}</span>
          </ToggleGroupItem>
        ))}
      </ToggleGroup>
      {rows.length === 0 ? (
        <p className="text-sm text-muted-foreground">Nothing here.</p>
      ) : (
        <ul className="divide-y rounded-md border" aria-label="Findings">
          {rows.map((f) => (
            <li key={f.id}>
              <button
                type="button"
                aria-current={selected === f.id ? "true" : undefined}
                onClick={() => onOpen(f.id)}
                className={cn(
                  "grid w-full grid-cols-[20px_minmax(0,1fr)_5.5rem] items-center gap-3 px-3 py-2 text-left outline-none focus-visible:bg-accent",
                  selected === f.id ? "bg-primary-soft text-foreground edge-l" : "hover:bg-state-hover",
                )}
              >
                <SeverityIcon severity={f.severity} />
                <span className="min-w-0">
                  <span className="block truncate text-sm">{f.summary}</span>
                  <span className="block truncate font-mono type-meta text-muted-foreground">
                    {f.category} · {f.nodes[0] ?? ""}
                    {f.nodes.length > 1 && ` and ${f.nodes.length - 1} more`}
                  </span>
                </span>
                <span className="text-xs">{DECISION_WORD[decisionOf(findings.review, f.id)]}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

/** One finding: where, the quoted evidence, the proposed fix, and your decision. */
export function FindingSheet({ importId, finding, decision, onClose }: { importId: string; finding?: Finding; decision?: Decision; onClose: () => void }) {
  const queries = useQueryClient();
  const [editing, setEditing] = useState<string | null>(null);
  const decide = useMutation({
    mutationFn: ({ d, note }: { d: string; note?: string }) => api("import_review", { id: importId, finding: finding?.id, decision: d, note }),
    onSuccess: () => {
      setEditing(null);
      void queries.invalidateQueries({ queryKey: ["import_findings", importId] });
    },
    onError: (e) => toast.error(`Not saved: ${String(e)}`),
  });
  const f = finding;
  return (
    <DetailSheet
      open={!!f}
      onClose={onClose}
      kind={f ? `Finding · ${f.category}` : "Finding"}
      title={f?.summary ?? ""}
      badge={f && <SeverityBadge severity={f.severity} />}
      actions={
        f &&
        (editing !== null ? (
          <>
            <Button variant="outline" onClick={() => setEditing(null)}>Cancel</Button>
            <Button disabled={!editing.trim() || decide.isPending} onClick={() => decide.mutate({ d: "edit", note: editing })}>
              <Icon name="edit" /> Save the edited fix
            </Button>
          </>
        ) : (
          <>
            {decision && (
              <Button variant="ghost" onClick={() => decide.mutate({ d: "clear" })}>
                Undecide
              </Button>
            )}
            <Button variant="outline" onClick={() => decide.mutate({ d: "reject" })} aria-pressed={decision?.decision === "reject"}>
              <Icon name="close" /> Reject
            </Button>
            <Button variant="outline" onClick={() => setEditing(decision?.note ?? f.proposed_fix)}>
              <Icon name="edit" /> Edit…
            </Button>
            <Button onClick={() => decide.mutate({ d: "accept" })} aria-pressed={decision?.decision === "accept"}>
              <Icon name="checkmark" /> Accept
            </Button>
          </>
        ))
      }
    >
      {f && (
        <>
          <SheetSection title="The fix it proposes" defaultOpen>
            {editing !== null ? (
              <div className="flex flex-col gap-1.5">
                <Label htmlFor="finding-fix">The fix as you'd have it</Label>
                <Textarea id="finding-fix" rows={5} value={editing} onChange={(e) => setEditing(e.target.value)} />
              </div>
            ) : (
              <p className="text-sm">{decision?.decision === "edit" && decision.note ? decision.note : f.proposed_fix}</p>
            )}
            <dl className="grid grid-cols-2 gap-3">
              <Fact label="Kind of fix">{f.fix_kind}</Fact>
              <Fact label="Your decision">{decision ? `${DECISION_WORD[decision.decision]} ${ago(decision.at)}` : "Waiting"}</Fact>
            </dl>
          </SheetSection>
          <SheetSection title="Evidence" count={f.evidence?.length ?? 0} defaultOpen>
            <MoreList
              items={f.evidence ?? []}
              empty={<p className="text-sm text-muted-foreground">No quote: a rule check found it.</p>}
              render={(e) => (
                <figure className="flex flex-col gap-1">
                  <blockquote className="border-l-2 pl-3 text-sm">{e.quote}</blockquote>
                  <figcaption className="font-mono type-meta text-muted-foreground">
                    {e.path}
                    {e.line ? `:${e.line}` : ""}
                  </figcaption>
                </figure>
              )}
            />
          </SheetSection>
          <SheetSection title="Where" count={f.nodes.length}>
            <MoreList items={f.nodes} render={(n) => <span className="font-mono text-xs">{n}</span>} />
          </SheetSection>
          <SheetSection title="Found by">
            <dl className="grid grid-cols-2 gap-3">
              <Fact label="Source">{f.source === "agent" ? `An agent, in pass ${f.pass ?? "?"}` : "A rule check"}</Fact>
              <Fact label="Confidence">{f.confidence}</Fact>
              <Fact label="Id">
                <span className="font-mono text-xs">{f.id}</span>
              </Fact>
            </dl>
          </SheetSection>
        </>
      )}
    </DetailSheet>
  );
}

/**
 * Fix-back (item 13): the accepted fixes go to the original through its own process. Yours gets
 * a branch for your review, made beside your checkout and never pushed; an employer's gets nothing.
 */
function FixBack({ info, accepted }: { info: ImportInfo; accepted: number }) {
  const queries = useQueryClient();
  const [open, setOpen] = useState(false);
  const [owner, setOwner] = useState<"personal" | "employer">("personal");
  const send = useMutation({
    mutationFn: () => api<ImportInfo>("import_fixback", { id: info.id, owner }),
    onSuccess: (i) => {
      void queries.invalidateQueries({ queryKey: ["imports"] });
      setOpen(false);
      toast(`Branch ${i.fixback?.branch} made in the original. Nothing was pushed.`);
    },
    onError: (e) => toast.error(`Nothing sent back: ${String(e)}`),
  });
  const fb = info.fixback;
  const git = !!info.snapshot?.commit;
  return (
    <div className="flex flex-col gap-2 rounded-md border px-3 py-3">
      <p className="text-sm font-medium">Fixes for the original</p>
      {fb ? (
        <>
          <p className="text-sm">
            A branch, <span className="selectable font-mono text-xs">{fb.branch}</span>, is in{" "}
            <span className="selectable font-mono text-xs">{info.source}</span> with {fb.files.length} {fb.files.length === 1 ? "file" : "files"} fixed
            {fb.left > 0 && `; ${fb.left} accepted ${fb.left === 1 ? "finding needs" : "findings need"} a person or an agent, listed in its commit message`}. Nothing was
            pushed.
          </p>
          <p className="text-xs text-muted-foreground">
            Review it with <span className="selectable font-mono">git log -p {fb.base.slice(0, 7)}..{fb.branch}</span> in that folder, then merge or delete it.
          </p>
        </>
      ) : (
        <div className="flex flex-wrap items-center gap-3">
          <p className="text-sm text-muted-foreground">
            {git
              ? `${accepted} accepted. Their mechanical fixes can go back to the original as a branch for your review.`
              : "The original wasn't a git workspace, so its fixes are copied by hand."}
          </p>
          <Button variant="outline" disabled={!git || accepted === 0} onClick={() => setOpen(true)}>
            <Icon name="branch" /> Send fixes back…
          </Button>
        </div>
      )}
      <Dialog open={open} onOpenChange={(next) => !next && setOpen(false)} closeOnOutsideClick={false}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Send fixes back to {info.name}?</DialogTitle>
            <DialogDescription>
              Fixes go back only through the original's own process. Your workspace gets a branch at the snapshot's commit, made beside your checkout so your work in
              progress is untouched; your hooks run as usual and nothing is pushed. An employer's workspace gets nothing from here.
            </DialogDescription>
          </DialogHeader>
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="fixback-owner">Whose workspace is the original?</Label>
            <NativeSelect id="fixback-owner" value={owner} onChange={(e) => setOwner(e.target.value === "employer" ? "employer" : "personal")}>
              <NativeSelectOption value="personal">Mine: make a branch for my review</NativeSelectOption>
              <NativeSelectOption value="employer">An employer's: send nothing</NativeSelectOption>
            </NativeSelect>
          </div>
          <DialogFooter>
            <Button variant="outline" onClick={() => setOpen(false)}>Cancel</Button>
            <Button
              disabled={send.isPending}
              onClick={() => {
                // The service refuses an employer's workspace too; the screen just says so.
                if (owner === "employer") {
                  setOpen(false);
                  toast("Nothing was sent: an employer's workspace takes fixes through its own review.");
                } else send.mutate();
              }}
            >
              {send.isPending ? <Spinner /> : <Icon name="branch" />} {owner === "personal" ? "Make the branch" : "Send nothing"}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}

function GateRow({ g }: { g: Gate }) {
  const state: RunState = g.passed === true ? "passed" : g.passed === false ? "failed" : "never";
  const label = g.passed === true ? "Pass" : g.passed === false ? "Fail" : "Tracked";
  return (
    <li className="flex flex-col gap-1 px-3 py-2">
      <div className="grid grid-cols-[6rem_minmax(0,1fr)] items-start gap-3">
        <RunBadge state={state} label={label} />
        <div className="min-w-0">
          <p className="text-sm font-medium">
            {g.metric}. {g.name}
          </p>
          <p className="text-xs text-muted-foreground">
            {g.value}. Target: {g.target}.
          </p>
          {g.note && <p className="text-xs text-muted-foreground">{g.note}</p>}
          {g.passed === false && g.examples && g.examples.length > 0 && (
            <ul className="mt-1 flex flex-col gap-0.5">
              {g.examples.slice(0, 8).map((x) => (
                <li key={x} className="truncate font-mono type-meta">
                  {x}
                </li>
              ))}
            </ul>
          )}
        </div>
      </div>
    </li>
  );
}

function Write({ info }: { info: ImportInfo }) {
  const queries = useQueryClient();
  const [dest, setDest] = useState("");
  const write = useMutation({
    mutationFn: () => api<ImportInfo>("import_write", { id: info.id, dest: dest.trim() }),
    onSuccess: (i) => {
      void queries.invalidateQueries({ queryKey: ["imports"] });
      setDest("");
      toast(i.written?.passed ? "Written, and every gate passes." : "Written. A gate fails; the scorecard says which.");
    },
    onError: (e) => toast.error(`Nothing written: ${String(e)}`),
  });
  const can = info.state === "ready" || info.state === "scanned" || info.state === "written";
  const w = info.written;
  return (
    <>
      {w && (
        <>
          <p className="text-sm">
            Written to <span className="selectable font-mono text-xs">{w.dest}</span>
            {w.fixed.length > 0 && `, with ${w.fixed.length} accepted fixes applied`}. {w.passed ? "Every gate passes." : "A gate fails."}
          </p>
          <ul className="divide-y rounded-md border" aria-label="Scorecard">
            {w.scorecard.gates.map((g) => (
              <GateRow key={g.metric} g={g} />
            ))}
          </ul>
        </>
      )}
      {can ? (
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="import-dest">{w ? "Write again, into another new folder" : "The new workspace's folder"}</Label>
          <div className="flex flex-wrap items-center gap-2">
            <div className="min-w-0 flex-1">
              <Input
                id="import-dest"
                value={dest}
                onChange={(e) => setDest(e.target.value)}
                placeholder={`/Users/you/Projects/${folderName(info.source)}-imported`}
                aria-describedby="import-dest-help"
              />
            </div>
            <Button disabled={!dest.trim() || write.isPending} onClick={() => write.mutate()}>
              {write.isPending ? <Spinner /> : <Icon name="folder--add" />} Write the new workspace
            </Button>
          </div>
          <p id="import-dest-help" className="text-xs text-muted-foreground">
            A full path to a new or empty folder, outside the original. It gets a copy of the snapshot with your accepted fixes applied, then a scorecard
            against the snapshot.
          </p>
        </div>
      ) : (
        <p className="text-sm">After the pre-pass, with or without a scan.</p>
      )}
    </>
  );
}

function NewImport({ open, onClose, onStarted }: { open: boolean; onClose: () => void; onStarted: (i: ImportInfo) => void }) {
  const queries = useQueryClient();
  const [source, setSource] = useState("");
  const start = useMutation({
    mutationFn: () => api<ImportInfo>("import_prepare", { source: source.trim() }),
    onSuccess: (i) => {
      void queries.invalidateQueries({ queryKey: ["imports"] });
      onStarted(i);
      setSource("");
      onClose();
    },
    onError: (e) => toast.error(`Couldn't start: ${String(e)}`),
  });
  return (
    <Dialog open={open} onOpenChange={(next) => !next && onClose()} closeOnOutsideClick={false}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Import a workspace</DialogTitle>
          <DialogDescription>
            The app takes a read-only snapshot of the folder (at its last commit, for a git workspace) and reads that. Nothing in the original is written.
          </DialogDescription>
        </DialogHeader>
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="import-source">The folder's full path</Label>
          <Input
            id="import-source"
            value={source}
            onChange={(e) => setSource(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && source.trim() && !start.isPending) start.mutate();
            }}
            placeholder="/Users/you/Documents/Research vault"
          />
        </div>
        <DialogFooter>
          <Button variant="outline" onClick={onClose}>Cancel</Button>
          <Button disabled={!source.trim() || start.isPending} onClick={() => start.mutate()}>
            {start.isPending ? <Spinner /> : <Icon name="download" />} Take the snapshot
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
