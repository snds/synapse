// Import through the holding area (Stage L item L6.9, plan 18 §7.4, journey J6; SY-100 to SY-104).
// Four steps: pick a folder (a read-only quick look first), the quick scan (free; the deep scan's
// estimate beside it), the holding area (every item live, dead or unsure, with its evidence) and
// its batches through the adopt gate, then the layout map. The UI shows state and actions; the
// evidence is the engine's (D271). Dead items stay in the holding area: nobody is asked about them
// one by one (D264). Every write is a proposal for review.
import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate, useSearch } from "@tanstack/react-router";
import brand from "@brand/brand.json";
import {
  AppFrameColumn, AppFrameInset, Badge, Banner, Button, Checkbox, DiffBlock, FieldRow, FieldRowValue, FilterChip, FilterChipGroup, Icon, ListRow,
  Metric, NeedsYou, SectionHeader, Skeleton, Step as StepRow, Steps, StepsFolio, Table, TableBody, TableCell, TableHead, TableHeader, TableRow,
  TextField, ToggleGroup, ToggleGroupItem, toast, useAppFrame,
} from "@unicron/ui";
import { PlaceHead } from "@/shared/PlaceHead";
import { api } from "@/lib/engine";
import { errorText } from "@/lib/approvals";
import { counted } from "@/lib/remedy";
import { dollars, tokens } from "@/lib/imports";
import {
  batchMeta, batchState, filterItems, folderKind, folderToAsk, gitLine, holdingFooter, itemMeta, KIND_WORDS, lookHint, mapFooter, overline, promotable,
  promoteLabel, routingLines, size, stepIndex, STEPS, SURE_WORDS, VERDICT_WORDS,
  type Holding, type Info, type Look, type Preview, type StepName, type VerdictFilter,
} from "@/lib/holding";

/** The deep scan's price per million tokens, as Imports shows it (Stage 3's scan, Sonnet). */
const USD_PER_MTOK = 3;

const holdingQuery = (id: string) => ({ queryKey: ["holding", id], queryFn: () => api<Holding>("holding_get", { id }), staleTime: 0 });

export function HoldingView() {
  const { id, step, item, batch, filter } = useSearch({ from: "/import/holding" });
  const navigate = useNavigate({ from: "/import/holding" });
  const s: StepName = id ? (step ?? "sort") : "pick";
  const go = (next: Partial<{ id: string; step: StepName; item?: string; batch?: number; filter?: VerdictFilter }>) =>
    void navigate({ search: (prev) => ({ ...prev, item: undefined, batch: undefined, ...next, filter: next.filter === "all" ? undefined : (next.filter as never) }) });
  const exit = () => void navigate({ to: "/import" });
  const titles: Record<StepName, string> = {
    pick: "Bring an existing workspace",
    scan: "Scan the workspace",
    sort: "Every item, live or dead, with its evidence",
    promote: "Promote in batches",
    map: `Map your folders to ${brand.name}'s kinds`,
  };
  const lines: Record<StepName, string> = {
    pick: "Choose a folder or a git repo.",
    scan: "The quick scan is free. The deep scan costs tokens.",
    sort: "Live items move in batches. Dead items stay here, archived.",
    promote: "Preview each batch, then promote it.",
    map: "Your folder names stay as they are.",
  };
  return (
    <AppFrameColumn>
      <PlaceHead
        overline={overline(s)}
        title={titles[s]}
        meta={lines[s]}
        // A sentence, so a line under the title: beside a phone's title it squeezed to a word or two.
        metaPosition="below"
        waiting={false}
        actions={<Button variant="secondary" onClick={exit}>Save and exit</Button>}
      />
      <AppFrameInset>
        <div className="flex flex-col gap-8 pb-8">
          <ImportSteps step={s} />
          {s === "pick" && <Pick onStarted={(i) => go({ id: i, step: "scan" })} onBack={exit} />}
          {s !== "pick" && id && (
            <Steps4 id={id} step={s} item={item} batch={batch} filter={(filter ?? "all") as VerdictFilter} go={go} />
          )}
        </div>
      </AppFrameInset>
    </AppFrameColumn>
  );
}

/**
 * Where the person is, in one line: `STEP 03 // 04  Sort and promote`. The designs draw a stepper
 * across the top bar (DESIGN-L G6); Unicron 1.1.0 has no horizontal stepper yet, so the folio
 * stands in for it on every size.
 */
function ImportSteps({ step }: { step: StepName }) {
  const at = stepIndex(step);
  return <StepsFolio current={at + 1} total={STEPS.length} title={STEPS[at]} />;
}

function Footer({ caption, children }: { caption: string; children: React.ReactNode }) {
  const frame = useAppFrame();
  return (
    <div data-slot="holding-footer" className={frame.phone ? "flex flex-col gap-3 pt-6" : "sticky bottom-0 z-10 flex flex-wrap items-center gap-3 border-t bg-background py-4"}>
      <p className="type-caption min-w-0 flex-1 text-text-secondary" role="status">{caption}</p>
      {children}
    </div>
  );
}

// SY-100 -------------------------------------------------------------------------------------

function Pick({ onStarted, onBack }: { onStarted: (id: string) => void; onBack: () => void }) {
  const frame = useAppFrame();
  const [kind, setKind] = useState<"folder" | "repo">("folder");
  const [folder, setFolder] = useState("");
  const [asked, setAsked] = useState("");
  const look = useQuery({ queryKey: ["holding_look", asked], queryFn: () => api<Look>("holding_look", { folder: asked }), enabled: !!asked, retry: false });
  const start = useMutation({
    mutationFn: () => api<{ info: Info }>("holding_start", { folder: asked }),
    onSuccess: (r) => onStarted(r.info.id),
  });
  const l = look.data;
  return (
    <>
      <div className={frame.phone ? "flex flex-col gap-8" : "flex items-start gap-12"}>
        <div className="flex min-w-0 flex-1 flex-col gap-4">
          <ToggleGroup spacing={0} variant="outline" aria-label="What to bring" value={[kind]} onValueChange={(v: string[]) => v[0] && setKind(v[0] as "folder" | "repo")}>
            <ToggleGroupItem value="folder">Folder on this Mac</ToggleGroupItem>
            <ToggleGroupItem value="repo">Git repo</ToggleGroupItem>
          </ToggleGroup>
          <TextField
            label={kind === "folder" ? "Folder" : "The repo's folder"}
            value={folder}
            placeholder="~/Projects/Workspace"
            helper={l ? lookHint(l) : kind === "repo" ? "A clone on this Mac. Its last commit is read; unsaved changes are left out." : "Its full path."}
            error={look.isError ? errorText(look.error) : undefined}
            onChange={(e) => setFolder(e.target.value)}
            onBlur={() => folder.trim() && setAsked(folder.trim())}
          />
          <div>
            <Button variant="secondary" disabled={!folder.trim()} onClick={() => setAsked(folder.trim())}>
              <Icon name="folder" /> {l ? "Look at another folder" : "Look at this folder"}
            </Button>
          </div>
          {look.isPending && asked && <Skeleton variant="row" />}
          {l && (
            <section aria-label="Quick look" className="flex flex-col pt-4">
              <SectionHeader title="Quick look · read only" level={3} />
              <FieldRow label="Files"><FieldRowValue>{`${l.files.toLocaleString("en-US")} in ${counted(l.folders, "folder")}`}</FieldRowValue></FieldRow>
              <FieldRow label="Git"><FieldRowValue truncate="wrap">{gitLine(l)}</FieldRowValue></FieldRow>
              <FieldRow label="Loaded by"><FieldRowValue>{l.apps.length ? `${l.apps.join(" and ")} on this Mac` : "No agent app's files found"}</FieldRowValue></FieldRow>
              <FieldRow label="Size"><FieldRowValue>{size(l.bytes)}</FieldRowValue></FieldRow>
            </section>
          )}
        </div>
        <div className={frame.phone ? "flex flex-col gap-4" : "flex w-[420px] shrink-0 flex-col gap-4"}>
          <Banner tone="info" icon="security" title="Your originals are never touched" />
          <SectionHeader title="What happens next" level={3} />
          <Steps aria-label="What happens next">
            <StepRow title="Scan: see the cost first, then approve" statusLabel={null} />
            <StepRow title="Sort: each item live or dead, with evidence" statusLabel={null} />
            <StepRow title="Promote in batches, with a preview" statusLabel={null} />
            <StepRow title={`Map your folder names to ${brand.name}'s kinds`} statusLabel={null} />
          </Steps>
        </div>
      </div>
      {start.isError && <Banner tone="critical" title="The scan didn't start" body={errorText(start.error)} />}
      <Footer caption="Nothing is copied until you approve the scan estimate.">
        <Button variant="secondary" onClick={onBack}>Back</Button>
        <Button loading={start.isPending} disabled={!l} disabledReason={!l ? "Look at a folder first." : undefined} onClick={() => start.mutate()}>
          Estimate the scan
        </Button>
      </Footer>
    </>
  );
}

// SY-101 to SY-104 ----------------------------------------------------------------------------

type Go = (next: Partial<{ id: string; step: StepName; item?: string; batch?: number; filter?: VerdictFilter }>) => void;

function Steps4({ id, step, item, batch, filter, go }: { id: string; step: StepName; item?: string; batch?: number; filter: VerdictFilter; go: Go }) {
  const h = useQuery(holdingQuery(id));
  if (h.isPending) return <Skeleton variant="row" />;
  if (h.isError) return <Banner tone="critical" title="Couldn't read this import" body={errorText(h.error)} />;
  const data = h.data;
  if (step === "scan") return <Scan h={data} go={go} />;
  if (step === "sort") return <Sort h={data} item={item} filter={filter} go={go} />;
  if (step === "promote") return <Promote h={data} batch={batch} go={go} />;
  return <MapLayout h={data} go={go} />;
}

function Scan({ h, go }: { h: Holding; go: Go }) {
  const frame = useAppFrame();
  const usd = (h.info.deep_tokens / 1_000_000) * USD_PER_MTOK;
  const n = h.sort.items.length;
  return (
    <>
      <section aria-label="The estimate" className="flex flex-col gap-3">
        <SectionHeader title="The estimate" level={3} />
        <div className={frame.phone ? "flex flex-col gap-4" : "grid grid-cols-3 gap-4"}>
          <Metric label="Quick scan" value="Free" delta="Names, fingerprints, git, the route log" />
          <Metric label="Deep scan" value={dollars(usd)} delta={`About ${tokens(h.info.deep_tokens)} · runs from Imports`} />
          <Metric label="Items" value={n.toLocaleString("en-US")} delta={`${h.sort.live} live · ${h.sort.dead} dead · ${h.sort.unsure} unsure`} />
        </div>
      </section>
      <div className={frame.phone ? "flex flex-col gap-8" : "flex items-start gap-12"}>
        <section aria-label="Quick scan" className="flex min-w-0 flex-1 flex-col gap-3">
          <SectionHeader title="Quick scan · done" level={3} />
          <p className="type-subtitle">{`Read ${counted(n, "item")}`}</p>
          <p className="type-caption text-text-secondary">Free · originals untouched</p>
        </section>
        <section aria-label="What it did" className={frame.phone ? "flex flex-col gap-3" : "flex w-[460px] shrink-0 flex-col gap-3"}>
          <SectionHeader title="What it did" count={5} level={3} />
          <Steps aria-label="What it did">
            <StepRow title={`Fingerprint every file (${h.layout.files.toLocaleString("en-US")})`} status="done" statusLabel={null} />
            <StepRow title="Read git history for each item" status={h.sort.history ? "done" : "failed"} statusLabel={h.sort.history ? null : "No history"} />
            <StepRow title="Read the route log and change ledger" status="done" statusLabel={h.sort.route_log_from ? null : "No route log"} />
            <StepRow title="Check which agent apps name each item" status="done" statusLabel={null} />
            <StepRow title="Mark each item live or dead, with evidence" status="done" statusLabel={null} />
          </Steps>
        </section>
      </div>
      <Footer caption={h.sort.route_log_covers ? "The route log is long enough to show what isn't loaded." : "The route log is short, so quiet items are unsure, not dead."}>
        <Button onClick={() => go({ step: "sort" })}>See the results</Button>
      </Footer>
    </>
  );
}

function Sort({ h, item, filter, go }: { h: Holding; item?: string; filter: VerdictFilter; go: Go }) {
  const frame = useAppFrame();
  const queries = useQueryClient();
  const shown = filterItems(h.sort.items, filter);
  const open = h.sort.items.find((i) => i.path === item);
  const overrule = useMutation({
    mutationFn: (v: { item: string; verdict: "live" | "dead" }) => api("holding_overrule", { id: h.info.id, ...v }),
    onSuccess: () => void queries.invalidateQueries({ queryKey: ["holding", h.info.id] }),
  });
  const connect = useMutation({
    mutationFn: () => api<{ proposal: { title: string } | null }>("holding_connect", { id: h.info.id }),
    onSuccess: (r) => {
      void queries.invalidateQueries({ queryKey: ["proposals"] });
      toast(r.proposal ? `Saved for review: ${r.proposal.title}.` : "It's connected already.");
    },
  });
  const LIMIT = 200;
  return (
    <>
      <FilterChipGroup label="Verdict" value={filter} onValueChange={(v) => go({ step: "sort", filter: (v || "all") as VerdictFilter })}>
        <FilterChip value="all" count={h.sort.items.length}>All</FilterChip>
        <FilterChip value="live" count={h.sort.live}>Live</FilterChip>
        <FilterChip value="dead" count={h.sort.dead}>Dead</FilterChip>
        <FilterChip value="unsure" count={h.sort.unsure}>Unsure</FilterChip>
      </FilterChipGroup>
      <div className={frame.phone ? "flex flex-col gap-8" : "flex items-start gap-10"}>
        <ul aria-label="Items" className="flex min-w-0 flex-1 flex-col">
          {shown.slice(0, LIMIT).map((i) => (
            <ListRow
              key={i.path}
              render={<li />}
              title={i.name}
              meta={itemMeta(i)}
              metaStyle="label"
              status={VERDICT_WORDS[i.verdict]}
              tone={i.verdict === "live" ? "live" : undefined}
              selected={i.path === item}
              onClick={() => go({ step: "sort", item: i.path, filter })}
            />
          ))}
          {shown.length > LIMIT && <li className="type-caption px-4 py-3 text-text-label">{`${(shown.length - LIMIT).toLocaleString("en-US")} more. Narrow by verdict to see them.`}</li>}
        </ul>
        <aside aria-label="Evidence" className={frame.phone ? "flex flex-col gap-3" : "flex w-[420px] shrink-0 flex-col gap-3"}>
          {open ? (
            <>
              <SectionHeader title={`Why ${open.verdict} · ${open.name}`} level={3} />
              <div className="flex flex-col">
                {open.evidence.lines.map(([label, value]) => (
                  <FieldRow key={label} label={label}><FieldRowValue truncate="wrap">{value}</FieldRowValue></FieldRow>
                ))}
              </div>
              <div className="flex flex-wrap gap-2">
                {open.verdict !== "live" && (
                  <Button variant="secondary" loading={overrule.isPending} onClick={() => overrule.mutate({ item: open.path, verdict: "live" })}>It is still used</Button>
                )}
                {open.verdict === "unsure" && (
                  <Button variant="secondary" onClick={() => overrule.mutate({ item: open.path, verdict: "dead" })}>Leave it here</Button>
                )}
              </div>
            </>
          ) : (
            <p className="type-body text-text-label">Choose an item to see its evidence.</p>
          )}
          {h.sort.unsure > 0 && (
            <NeedsYou look="card"
              title={`Needs you · ${h.sort.unsure} unsure`}
              body={`${counted(h.sort.unsure, "item")} have mixed or missing evidence. Review them in one batch.`}
              action={<Button variant="default" onClick={() => go({ step: "sort", filter: "unsure" })}>{`Review ${h.sort.unsure}`}</Button>}
              secondaryAction={<Button variant="secondary" onClick={() => go({ step: "sort", filter: "all" })}>Later</Button>}
            />
          )}
        </aside>
      </div>
      {connect.isError && <Banner tone="critical" title="Not saved" body={errorText(connect.error)} />}
      <Footer caption={holdingFooter(h)}>
        {!h.connected && (
          <Button variant="secondary" loading={connect.isPending} onClick={() => connect.mutate()}>Connect the holding area</Button>
        )}
        <Button
          disabled={!h.connected || h.sort.live === 0}
          disabledReason={!h.connected ? "Connect the holding area first: its proposal is waiting for review." : h.sort.live === 0 ? "Nothing is live." : undefined}
          onClick={() => go({ step: "promote", batch: 1 })}
        >
          Promote live items
        </Button>
      </Footer>
    </>
  );
}

function Promote({ h, batch, go }: { h: Holding; batch?: number; go: Go }) {
  const frame = useAppFrame();
  const queries = useQueryClient();
  const n = batch ?? 1;
  const [hold, setHold] = useState<ReadonlySet<string>>(new Set());
  const [yes, setYes] = useState<ReadonlySet<string>>(new Set());
  useEffect(() => {
    setHold(new Set());
    setYes(new Set());
  }, [n]);
  const preview = useQuery({
    queryKey: ["holding_preview", h.info.id, n, [...hold].sort()],
    queryFn: () => api<Preview>("holding_preview", { id: h.info.id, batch: n, hold: [...hold], consent: [...yes] }),
    staleTime: 0,
    retry: false,
  });
  const promote = useMutation({
    mutationFn: (digest: string) => api<{ proposal: { title: string } }>("holding_promote", { id: h.info.id, batch: n, hold: [...hold], consent: [...yes], digest }),
    onSuccess: (r) => {
      void queries.invalidateQueries({ queryKey: ["proposals"] });
      void queries.invalidateQueries({ queryKey: ["holding", h.info.id] });
      toast(`Saved for review: ${r.proposal.title}.`);
    },
  });
  const p = preview.data;
  const { going, tools } = p ? promotable(p.items, hold) : { going: [], tools: [] };
  const waiting = tools.filter((t) => !yes.has(t.id));
  const done = h.batches.filter((b) => batchState(b, h.promoted, false) === "Promoted").length;
  const toggle = (set: (f: (s: ReadonlySet<string>) => ReadonlySet<string>) => void, key: string, on: boolean) =>
    set((s) => {
      const next = new Set(s);
      if (on) next.add(key);
      else next.delete(key);
      return next;
    });
  const lines = p ? routingLines(p) : [];
  return (
    <>
      <div className={frame.phone ? "flex flex-col gap-8" : "flex items-start gap-10"}>
        <section aria-label="Batches" className={frame.phone ? "flex flex-col" : "flex w-[440px] shrink-0 flex-col"}>
          <SectionHeader title="Batches" count={h.batches.length} level={3} />
          <ul className="flex flex-col">
            {h.batches.map((b) => {
              const state = batchState(b, h.promoted, b.n === n);
              return (
                <ListRow
                  key={b.n}
                  render={<li />}
                  index={String(b.n).padStart(2, "0")}
                  title={b.title}
                  meta={batchMeta(b)}
                  metaStyle="label"
                  status={state}
                  tone={state === "Promoted" ? "live" : undefined}
                  selected={b.n === n}
                  onClick={() => go({ step: "promote", batch: b.n })}
                />
              );
            })}
          </ul>
        </section>
        <section aria-label="Batch preview" className="flex min-w-0 flex-1 flex-col gap-3">
          {preview.isPending && <Skeleton variant="row" />}
          {preview.isError && <Banner tone="critical" title="Couldn't open the gate" body={errorText(preview.error)} />}
          {p && (
            <>
              <SectionHeader title={`Batch ${String(n).padStart(2, "0")} · ${p.batch.title}`} count={p.items.length} level={3} />
              {(() => {
                const can = p.items.filter((r) => !r.held || r.held === "You held it back");
                const on = can.filter((r) => !hold.has(r.item)).length;
                return (
                  <label className="type-ui flex items-start gap-2.5">
                    <Checkbox
                      checked={on > 0 && on === p.items.length}
                      indeterminate={on > 0 && on < p.items.length}
                      onCheckedChange={(all) => setHold(all === true ? new Set() : new Set(can.map((r) => r.item)))}
                    />
                    <span>{`All ${counted(p.items.length, "item")} (${on} selected)`}</span>
                  </label>
                );
              })()}
              <ul aria-label="Items in this batch" className="flex flex-col gap-2">
                {p.items.map((r) => {
                  const blocked = !!r.held && r.held !== "You held it back";
                  return (
                    <li key={r.item}>
                      <label className="type-ui flex items-start gap-2.5">
                        <Checkbox checked={!r.held && !hold.has(r.item)} disabled={blocked} onCheckedChange={(on) => toggle(setHold, r.item, on !== true)} />
                        <span className="min-w-0 [overflow-wrap:anywhere]">{r.held && blocked ? `${r.name ?? r.item}: ${r.held}` : (r.name ?? r.item)}</span>
                      </label>
                    </li>
                  );
                })}
              </ul>
              {tools.length > 0 && (
                <div className="flex flex-col gap-2">
                  <SectionHeader title="Needs your yes" count={tools.length} level={4} />
                  {tools.map((t) => (
                    <label key={t.id + t.item} className="type-ui flex items-start gap-2.5">
                      <Checkbox checked={yes.has(t.id)} onCheckedChange={(on) => toggle(setYes, t.id, on === true)} />
                      <span className="min-w-0 [overflow-wrap:anywhere]">{`${t.label} in ${t.item}`}</span>
                    </label>
                  ))}
                </div>
              )}
              {lines.length > 0 && (
                <DiffBlock path="Routing · what changes" lines={lines} additions={lines.length} deletions={0} stats />
              )}
              <p className="type-caption text-text-secondary">Each item goes through the adopt gate. Undo puts every byte back.</p>
            </>
          )}
        </section>
      </div>
      {promote.isError && <Banner tone="critical" title="Not saved" body={errorText(promote.error)} />}
      <Footer caption={`${done} of ${h.batches.length} batches promoted`}>
        <Button variant="secondary" onClick={() => go({ step: n < h.batches.length ? "promote" : "map", batch: n < h.batches.length ? n + 1 : undefined })}>
          {n < h.batches.length ? "Skip this batch" : "Map the layout"}
        </Button>
        <Button
          loading={promote.isPending}
          disabled={!p || going.length === 0 || waiting.length > 0}
          disabledReason={!p ? undefined : going.length === 0 ? "Nothing in this batch can go in." : waiting.length > 0 ? `Say yes to each tool first (${waiting.length} waiting).` : undefined}
          onClick={() => p && promote.mutate(p.digest)}
        >
          {promoteLabel(going.length)}
        </Button>
      </Footer>
    </>
  );
}

function MapLayout({ h, go }: { h: Holding; go: Go }) {
  const frame = useAppFrame();
  const queries = useQueryClient();
  const ask = folderToAsk(h.layout);
  const choose = useMutation({
    mutationFn: (v: { folder: string; kind: string }) => api("holding_layout", { id: h.info.id, ...v }),
    onSuccess: () => void queries.invalidateQueries({ queryKey: ["holding", h.info.id] }),
  });
  const done = () => {
    toast("Import finished. Dead items stay in the holding area.");
    void go({ step: "sort" });
  };
  return (
    <>
      <div className={frame.phone ? "flex flex-col gap-8" : "flex items-start gap-10"}>
        <div className="min-w-0 flex-1">
        <Table label="Your folders">
          <TableHeader>
            <TableRow>
              <TableHead>Your folder</TableHead>
              <TableHead>{`${brand.name} kind`}</TableHead>
              <TableHead>How sure</TableHead>
              <TableHead>Why</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {h.layout.folders.map((f) => (
              <TableRow key={f.folder}>
                <TableCell>{f.folder}</TableCell>
                <TableCell>{folderKind(f)}</TableCell>
                <TableCell>
                  <Badge tone={f.sure === "unsure" && f.folder === ask?.folder ? "warning" : undefined}>{SURE_WORDS[f.sure]}</Badge>
                </TableCell>
                <TableCell>{f.folder === ask?.folder ? "See the question" : f.why}</TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
        </div>
        <aside aria-label="Question" className={frame.phone ? "flex flex-col gap-3" : "flex w-[400px] shrink-0 flex-col gap-3"}>
          {ask && (
            <>
              <NeedsYou look="card"
                title="Needs you · 1 folder"
                body={`Where does ${ask.folder} belong? ${ask.why}.`}
                action={<Button variant="default" loading={choose.isPending} onClick={() => choose.mutate({ folder: ask.folder, kind: "context" })}>{KIND_WORDS.context}</Button>}
                secondaryAction={<Button variant="secondary" onClick={() => choose.mutate({ folder: ask.folder, kind: "knowledge" })}>{KIND_WORDS.knowledge}</Button>}
              />
              <div>
                <Button variant="secondary" onClick={() => choose.mutate({ folder: ask.folder, kind: "reference" })}>Make it references</Button>
              </div>
            </>
          )}
          <section aria-label="Your layout" className="flex flex-col pt-4">
            <SectionHeader title="Your layout" level={3} />
            <FieldRow label="Saved as"><FieldRowValue>{h.layout.own_dialect ? "Your own layout" : `The ${h.layout.dialect} layout`}</FieldRowValue></FieldRow>
            <FieldRow label="Checks"><FieldRowValue>Use your folder names</FieldRowValue></FieldRow>
          </section>
        </aside>
      </div>
      <Footer caption={mapFooter(h.layout)}>
        <Button variant="secondary" onClick={() => go({ step: "promote", batch: 1 })}>Back</Button>
        <Button onClick={done}>Finish import</Button>
      </Footer>
    </>
  );
}
