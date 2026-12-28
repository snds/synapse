import { useState } from "react";
import brand from "@brand/brand.json";
import { counted } from "@/lib/remedy";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Button, Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle,
  Icon, Input, Label, NativeSelect, NativeSelectOption, Spinner, Textarea,
  AdaptiveDialog, AppFrameInset, Badge, ConfirmDialog, RadioGroup, RadioRow, Banner, FieldRow, FilterChip, FilterChipGroup, FieldRowValue, ListRow, SectionHeader, Step as StepRow, Steps, StepsFolio, TextField, stepStatusWords, useAppFrame, type StepStatus,
} from "@unicron/ui";
import { useNavigate, useSearch } from "@tanstack/react-router";
import { toast } from "@unicron/ui";
import { DetailSheet, Fact, MoreList, SheetSection } from "@/components/DetailSheet";
import { PlaceHead } from "@/shared/PlaceHead";
import { DetailColumn, ListDetail, NothingChosen, useBlockInHead } from "@/shared/list-detail";
import { ListRead } from "@/shared/list-states";
import { count3 } from "@/places/checks/model";
import { RunBadge, SeverityBadge, type RunState } from "@/components/Status";
import { SeverityMark as SeverityIcon } from "@/shared/severity";
import { api, importFindingsQuery, importsQuery } from "@/lib/engine";
import {
  decisionOf, dollars, filterFindings, folderName, progress, STATE_WORDS, steps, tokens,
  type Decision, type Finding, type Findings, type Gate, type ImportInfo, type ReviewFilter, type Step,
} from "@/lib/imports";
import { ago } from "@/lib/resume";
import { Scorecards } from "@/places/workspaces/Scorecards";
import { useWorkspaceList } from "@/shell/workspaces";
import type { Severity } from "@/mock/data";
import { ClockTime, metaLine } from "@/shared/ClockTime";

/**
 * Imports (Stage 3 item 6, journey 3; the briefs' Y-23): the imports on the left, one open beside
 * them (pushed on a phone and at medium width). Five steps, top to bottom: a read-only snapshot
 * and its inventory, the pre-pass, the deep scan (only after you confirm its cost), your review
 * of what it found, then a new workspace written into a folder you pick and scored against the
 * snapshot. The original is never written. Every write's scorecard is listed under the imports.
 */
export function ImportView() {
  const { id, finding, filter, new: fresh } = useSearch({ from: "/import" });
  const navigate = useNavigate({ from: "/import" });
  const frame = useAppFrame();
  const list = useQuery(importsQuery);
  // "Import a folder" opens from its button, or from an address that asks for it (`new=1`).
  const [pressed, setStarting] = useState(false);
  const starting = pressed || !!fresh;
  const all = list.data ?? [];
  // Nothing is open until a press or a link (Y-23); arriving from a new import opens it.
  const current = all.find((i) => i.id === id);
  const findings = useQuery({ ...importFindingsQuery(current?.id ?? ""), enabled: !!current && (current.state === "scanned" || current.state === "written") });
  const chosen = findings.data?.findings.find((f) => f.id === finding);
  const pick = (next: string) => void navigate({ search: { id: next }, replace: frame.split });
  const blockHere = useBlockInHead();

  const listPart = (
    <>
      <PlaceHead
        overline={list.data ? `Imports · ${count3(all.length)}` : "Imports"}
        title="Imports"
        waiting={blockHere}
        actions={
          <>
            {/* L6.9: a long-grown workspace comes in through the holding area (SY-100). */}
            <Button variant="ghost" onClick={() => void navigate({ to: "/import/holding" })}>Bring a workspace</Button>
            <Button variant="secondary" onClick={() => setStarting(true)}><Icon name="folder" /> Import a folder</Button>
          </>
        }
      />
      <ListRead
        name="Imports"
        loadingLabel="Reading the imports"
        read={list}
        empty={all.length === 0}
        emptyWords={{ title: "No imports yet.", body: `Point ${brand.name} at a folder: it reads a copy, and the original is never changed.`, actionLabel: "Import a folder", onAction: () => setStarting(true) }}
        failedTitle="Couldn't read the imports"
      >
        <ul aria-label="Imports" className="flex flex-col pb-8">
          {all.map((i) => (
            <ListRow
              key={i.id}
              render={<li />}
              title={i.name}
              meta={metaLine(i.source, <ClockTime at={i.created} />)}
              metaStyle="label"
              status={i.state === "scanning" ? undefined : STATE_WORDS[i.state]}
              badge={i.state === "scanning" ? <Badge tone="live">Scanning</Badge> : i.state === "failed" ? <Badge tone="critical">Failed</Badge> : undefined}
              tone={i.state === "scanning" ? "live" : undefined}
              selected={frame.split && current?.id === i.id}
              onClick={() => pick(i.id)}
            />
          ))}
        </ul>
      </ListRead>
      {/* Every write's scorecard, under the imports (they were a view of Checks until 2026-11). */}
      <AppFrameInset>
        <Scorecards />
      </AppFrameInset>
    </>
  );

  return (
    <>
      {current && (
        <FindingSheet
          importId={current.id}
          finding={chosen}
          decision={chosen ? findings.data?.review[chosen.id] : undefined}
          onClose={() => navigate({ search: (prev) => ({ ...prev, finding: undefined }), replace: true })}
        />
      )}
      <ListDetail
        label="Imports"
        thing="an import"
        list={listPart}
        detail={
          current ? (
            <ImportSteps
              key={current.id}
              info={current}
              findings={findings.data}
              filter={filter ?? "all"}
              onFilter={(f) => navigate({ search: (prev) => ({ ...prev, filter: f === "all" ? undefined : f }), replace: true })}
              onOpen={(f) => navigate({ search: (prev) => ({ ...prev, finding: f }), replace: true })}
              selected={chosen?.id}
            />
          ) : (
            <AppFrameInset>
              <NothingChosen section="Imports" thing="an import" />
            </AppFrameInset>
          )
        }
        open={!!current}
        onBack={() => void navigate({ search: (prev) => ({ ...prev, id: undefined, finding: undefined, filter: undefined }) })}
      />
      <NewImport
        open={starting}
        onClose={() => {
          setStarting(false);
          if (fresh) void navigate({ search: (prev) => ({ ...prev, new: undefined }), replace: true });
        }}
        onStarted={(i) => void navigate({ search: { id: i.id } })}
      />
    </>
  );
}

const STEP_STATUS: Record<Step["status"], StepStatus> = { done: "done", current: "current", later: "upcoming", failed: "failed" };

/** One step's section: a folding header (#26), the current step open. */
function Section({ id, title, status, children }: { id: string; title: string; status: Step["status"]; children: React.ReactNode }) {
  return (
    <section id={`import-${id}`} aria-label={title} className="flex flex-col">
      <SectionHeader title={title} collapsible defaultOpen={status === "current" || status === "failed"} summary={stepStatusWords[STEP_STATUS[status]]}>
        <div className="flex flex-col gap-3 pt-3">{children}</div>
      </SectionHeader>
    </section>
  );
}

const pct = (x: number) => `${(x * 100).toFixed(1)}%`;

function ImportSteps({ info, findings, filter, onFilter, onOpen, selected }: {
  info: ImportInfo;
  findings?: Findings;
  filter: ReviewFilter;
  onFilter: (f: ReviewFilter) => void;
  onOpen: (id: string) => void;
  selected?: string;
}) {
  const frame = useAppFrame();
  const size = frame.phone ? "stacked" : "default";
  const all = steps(info);
  const st = Object.fromEntries(all.map((s) => [s.id, s.status])) as Record<Step["id"], Step["status"]>;
  const at = all.findIndex((s) => s.status === "current" || s.status === "failed");
  return (
    <DetailColumn overline={`Import · ${info.source}`} title={info.name} link={{ to: "/import", search: { id: info.id } }}>
      <div className="flex flex-col gap-8">
        {info.state === "failed" && info.error && <Banner tone="critical" title="It stopped." body={info.error} />}
        {frame.phone ? (
          at >= 0 && <StepsFolio current={at + 1} total={all.length} title={all[at].label} />
        ) : (
          <Steps aria-label="Steps">
            {all.map((s) => (
              <StepRow key={s.id} title={s.label} status={STEP_STATUS[s.status]} onClick={() => document.getElementById(`import-${s.id}`)?.scrollIntoView({ block: "start" })} />
            ))}
          </Steps>
        )}

        <Section id="snapshot" title="Snapshot and inventory" status={st.snapshot}>
          {info.state === "preparing" ? (
            <p role="status" className="type-body flex items-center gap-2"><Spinner /> Taking a read-only snapshot and reading it. A large workspace takes a minute.</p>
          ) : info.snapshot && info.inventory ? (
            <div className="flex flex-col">
              <FieldRow
                size={size}
                label="Snapshot"
                description={[
                  info.snapshot.uncommitted_left_out ? "Uncommitted changes were left out." : null,
                  info.snapshot.ignored_left_out ? `${counted(info.snapshot.ignored_left_out, "file")} its .gitignore keeps local were left out, so they're never scanned.` : null,
                ].filter(Boolean).join(" ") || undefined}
              >
                <FieldRowValue truncate="wrap">
                  {[counted(info.snapshot.files, "file"), `${info.snapshot.markdown_files.toLocaleString("en-US")} markdown`, info.snapshot.links ? counted(info.snapshot.links, "link") : null, info.snapshot.commit ? info.snapshot.commit.slice(0, 7) : "copied, not a git workspace"].filter(Boolean).join(" · ")}
                </FieldRowValue>
              </FieldRow>
              <FieldRow size={size} label="Format" description={info.dialect?.evidence.length ? info.dialect.evidence.join(", ") : undefined}>{info.dialect?.dialect ?? "unknown"}</FieldRow>
              <FieldRow size={size} label="Accounted for" description={`${pct(info.inventory.mapped)} typed · ${info.inventory.excluded.toLocaleString("en-US")} excluded · ${info.inventory.unknown.toLocaleString("en-US")} unknown`}>
                {pct(info.inventory.accounted)}
              </FieldRow>
            </div>
          ) : (
            <p className="type-body">Not read yet.</p>
          )}
        </Section>

        <Section id="prepass" title="Pre-pass" status={st.prepass}>
          {info.prepass ? <Prepass p={info.prepass} /> : <p className="type-body text-text-label">The files to read, the rule checks and how skills are reached come after the snapshot.</p>}
        </Section>

        <Section id="scan" title="Deep scan" status={st.scan}>
          <Scan info={info} />
        </Section>

        <Section id="review" title="Review" status={st.review}>
          {findings ? (
            <>
              <Review importId={info.id} findings={findings} filter={filter} onFilter={onFilter} onOpen={onOpen} selected={selected} />
              <FixBack info={info} accepted={Object.values(findings.review).filter((d) => d.decision !== "reject").length} />
            </>
          ) : (
            <p className="type-body text-text-label">What the scan finds comes here, each one to accept, edit or reject. You can also write a plain copy without a scan.</p>
          )}
        </Section>

        <Section id="write" title="Write and score" status={st.write}>
          <Write info={info} />
        </Section>
      </div>
    </DetailColumn>
  );
}

function Prepass({ p }: { p: NonNullable<ImportInfo["prepass"]> }) {
  const frame = useAppFrame();
  const size = frame.phone ? "stacked" : "default";
  const r = p.reach;
  const skills = r.routed + r.described + r.applied + r.invoked + r.bundled + r.named + r.unreachable.length;
  const reached = r.has_router
    ? `${r.routed} routed · ${r.bundled} in a hub's bundle · ${r.named} named by a reached skill`
    : `No router of its own: ${r.described} picked by description · ${r.applied} applied by the tool · ${r.invoked} commands`;
  return (
    <div className="flex flex-col">
      <FieldRow size={size} label="To read deeply" description={`${p.inventory_only.toLocaleString("en-US")} more counted, opened only to judge something`}>{counted(p.deep, "file")}</FieldRow>
      <FieldRow size={size} label="Skills" description={skills > 0 ? reached : undefined}>
        {skills === 0 ? "None" : r.unreachable.length === 0 ? `All ${skills.toLocaleString("en-US")} reachable` : `${r.unreachable.length} of ${skills.toLocaleString("en-US")} unreachable`}
      </FieldRow>
      <FieldRow size={size} label="Routing" description={p.foundations_late > 0 ? `${p.foundations_late} load a foundation after another skill` : undefined}>
        <FieldRowValue truncate="wrap">{p.baseline_requests > 0 ? `${p.baseline_requests.toLocaleString("en-US")} requests recorded, ${p.baseline_stable ? "the same both times" : "not the same twice"}` : "Nothing to record: no router"}</FieldRowValue>
      </FieldRow>
      <FieldRow size={size} label="Rule checks">
        {p.rule_findings.length === 0 ? (
          "Nothing found"
        ) : (
          <span className="flex flex-col gap-1">
            {p.rule_findings.map((x) => (
              <span key={x.check} className="flex items-center gap-2">
                <SeverityBadge severity={x.severity as Severity} count={x.count} />
                <span className="type-meta truncate font-mono">{x.check}</span>
              </span>
            ))}
          </span>
        )}
      </FieldRow>
    </div>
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
            <Icon name="search--locate" /> Scan
          </Button>
        </div>
      )}
      {(info.state === "scanning" || info.state === "scanned" || info.state === "written" || (info.state === "failed" && prog.ended > 0)) && (
        <>
          <p className="text-sm" aria-live="polite">
            {info.state === "scanning" ? `${prog.ended} of ${counted(prog.total, "pass", "passes")} done` : `${info.summary?.passes_complete.length ?? 0} of ${counted(prog.total, "pass", "passes")} complete`}
            {prog.cost > 0 && (info.state === "scanning" ? `, ${dollars(prog.cost)} so far` : `, ${dollars(prog.cost)} in all`)}
            {info.summary && `. ${info.summary.covered.toLocaleString()} of ${counted(info.summary.assigned, "file")} covered, ${counted(info.summary.findings, "finding")}.`}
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
  const [failed, setFailed] = useState("");
  const e = info.estimate;
  const start = useMutation({
    mutationFn: () =>
      api<ImportInfo>("import_scan", { id: info.id, confirm_tokens: e?.tokens, budget_usd: Number(budget) || 10, total_usd: total ? Number(total) : undefined }),
    onSuccess: () => {
      void queries.invalidateQueries({ queryKey: ["imports"] });
      toast("Scan started");
      onClose();
    },
    onError: (err) => setFailed(`The scan didn't start: ${String(err)}`),
  });
  if (!e) return null;
  return (
    <AdaptiveDialog
      open={open}
      onOpenChange={(next) => !next && onClose()}
      size="form"
      overline={`Import · ${info.name}`}
      title={`Scan ${info.name}?`}
      description={`${e.passes} Claude Code ${e.passes === 1 ? "pass" : "passes"} over ${e.files.toLocaleString("en-US")} files: about ${tokens(e.tokens)} of your Claude use. Each pass reads the snapshot with Read, Grep and Glob only, and nothing it reads can make it run or fetch anything.`}
      footer={
        <>
          <Button variant="secondary" onClick={onClose}>Cancel</Button>
          <Button loading={start.isPending} onClick={() => start.mutate()}>Start scan</Button>
        </>
      }
    >
      <div className="flex flex-col gap-6">
        <TextField label="Stop each pass at ($)" inputMode="decimal" value={budget} onChange={(ev) => setBudget(ev.target.value)} />
        <TextField label="Stop starting passes at ($)" inputMode="decimal" value={total} onChange={(ev) => setTotal(ev.target.value)} placeholder="No cap" />
        {failed && <p role="alert" className="type-caption text-critical-text">{failed}</p>}
      </div>
    </AdaptiveDialog>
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
        <div className="flex flex-col">
          {domains.map(([name, d]) => (
            <FieldRow key={name} size="stacked" label={`Domain: ${name}`} description={d.merges.length > 0 ? `To decide: ${d.merges.join("; ")}` : undefined}>
              <FieldRowValue truncate="wrap">{d.areas.map((a) => a.title ?? a.id).join(", ") || "No areas named"}</FieldRowValue>
            </FieldRow>
          ))}
          <FieldRow size="stacked" label="Across the workspace">
            {`${findings.synthesis?.decisions.length ?? 0} to decide · ${findings.synthesis?.spans_packets.length ?? 0} between areas`}
          </FieldRow>
        </div>
      )}
      <div className="pt-3">
        <FilterChipGroup label="Show findings" scroll value={filter} onValueChange={(v: string) => onFilter(v as ReviewFilter)}>
          {FILTERS.map((f) => (
            <FilterChip key={f.id} value={f.id} count={counts(f.id)}>{f.label}</FilterChip>
          ))}
        </FilterChipGroup>
      </div>
      {rows.length === 0 ? (
        <p className="type-body text-text-label">Nothing here.</p>
      ) : (
        <ul className="flex flex-col" aria-label="Findings">
          {rows.map((f) => {
            const decided = decisionOf(findings.review, f.id);
            return (
              <ListRow
                key={f.id}
                render={<li />}
                leading={<SeverityIcon severity={f.severity} />}
                title={f.summary}
                meta={[f.category, f.nodes[0], f.nodes.length > 1 ? `and ${f.nodes.length - 1} more` : null].filter(Boolean).join(" · ")}
                metaStyle="label"
                status={decided === "waiting" ? undefined : DECISION_WORD[decided]}
                selected={selected === f.id}
                onClick={() => onOpen(f.id)}
              />
            );
          })}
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
            {w.fixed.length > 0 && `, with ${counted(w.fixed.length, "accepted fix", "accepted fixes")} applied`}. {w.passed ? "Every gate passes." : "A gate fails."}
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

/**
 * Step 0, "Import a folder" (Y-23): which folder, and where it goes. "As a new workspace" takes the
 * snapshot here and opens the new import; "Into {workspace}" opens Import into this workspace on
 * that folder (Y-24).
 */
function NewImport({ open, onClose, onStarted }: { open: boolean; onClose: () => void; onStarted: (i: ImportInfo) => void }) {
  const queries = useQueryClient();
  const navigate = useNavigate();
  const { name: workspace } = useWorkspaceList();
  const [source, setSource] = useState("");
  const [where, setWhere] = useState<"new" | "into">("new");
  const [error, setError] = useState("");
  const [discard, setDiscard] = useState(false);
  const start = useMutation({
    mutationFn: () => api<ImportInfo>("import_prepare", { source: source.trim() }),
    onSuccess: (i) => {
      void queries.invalidateQueries({ queryKey: ["imports"] });
      onStarted(i);
      setSource("");
      onClose();
    },
    onError: (e) => setError(String(e)),
  });
  const go = () => {
    if (!source.trim()) return setError("Give the folder's full path.");
    if (where === "into") {
      const path = source.trim();
      setSource("");
      onClose();
      return void navigate({ to: "/merge", search: { path } });
    }
    if (!start.isPending) start.mutate();
  };
  const close = () => {
    setSource("");
    setError("");
    onClose();
  };
  return (
    <>
      <AdaptiveDialog
        open={open}
        onOpenChange={(next) => {
          if (next) return;
          if (source.trim()) setDiscard(true);
          else close();
        }}
        size="form"
        overline="Import"
        title="Import a folder"
        closeOnOutsideClick={!source}
        footer={
          <>
            <Button variant="secondary" onClick={() => (source.trim() ? setDiscard(true) : close())}>Cancel</Button>
            <Button loading={start.isPending} onClick={go}>Continue</Button>
          </>
        }
      >
        <div className="flex flex-col gap-6">
          <TextField
            label="The folder's full path"
            value={source}
            onChange={(e) => {
              setSource(e.target.value);
              setError("");
            }}
            onKeyDown={(e) => {
              if (e.key === "Enter") go();
            }}
            placeholder="/Users/you/Documents/Research vault"
            helper="An Obsidian vault, an AGENTS.md repo, Cursor rules, a skills folder, or a workspace like this one."
            error={error || undefined}
            autoComplete="off"
            spellCheck={false}
          />
          <div className="flex flex-col gap-2">
            <p aria-hidden className="type-overline text-text-label">Where it goes</p>
            <RadioGroup aria-label="Where it goes" value={where} onValueChange={(v) => setWhere(v as "new" | "into")}>
              <RadioRow
                value="new"
                label="As a new workspace"
                description={`${brand.name} reads a copy, fixes what you approve and scores the result. The original is never changed, except a branch you ask for at the end.`}
              />
              <RadioRow value="into" label={workspace ? `Into ${workspace}` : "Into this workspace"} description="Its files join this workspace as one change you can undo." />
            </RadioGroup>
          </div>
        </div>
      </AdaptiveDialog>
      <ConfirmDialog
        open={discard}
        onOpenChange={setDiscard}
        title="Discard changes?"
        description="The path you typed isn't kept."
        confirmLabel="Discard"
        cancelLabel="Keep editing"
        tone="destructive"
        onConfirm={() => {
          setDiscard(false);
          close();
        }}
      />
    </>
  );
}
