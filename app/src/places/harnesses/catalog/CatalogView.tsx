// Harnesses › the catalog (Stage L L4.1; Figma "Synapse — Stage L designs", SY-40 `8:13242`):
// every harness from the library, the workspace and every source, grouped by kind. Each row says
// what it controls (what it loads, in order), what it gates (what must pass before "done"), what
// it relies on and where that comes from, and its last run. Choosing a row opens it: where it
// comes from, whether it's reviewed and used, and whether it can block in each agent app; the copy
// the gate uses links to its diagram (L4.3, SY-41).
//
// It is Harnesses' first view, in place of the Stage H list: the proposed changes and the
// decisions that wait in projects still show above it. The drawn "New harness" opens SY-44 (L4.6,
// places/harnesses/author), and an open harness can be edited or retired from its sheet.
import brand from "@brand/brand.json";
import { useQuery } from "@tanstack/react-query";
import { Link, useNavigate, useSearch } from "@tanstack/react-router";
import {
  AppFrameColumn, AppFrameInset, Badge, Banner, Button, FieldRow, FilterChip, FilterChipGroup, IconTile, ListRow, SectionHeader, StatusOrb, Table, TableBody, TableCell, TableHead,
  TableHeader, TableRow, TruncatedText, formatNavCount, useAppFrame,
} from "@unicron/ui";
import { Fragment } from "react";
import { DetailSheet, SheetSection } from "@/components/DetailSheet";
import {
  GROUP_ORDER, blocksIn, controlsWords, entryKey, findEntry, gatesWords, groupCounts, grouped, metrics, originWords, runWord, shortName, supportsWords, groupWords,
  type CatalogEntry, type Show,
} from "@/lib/harness-catalog";
import type { HarnessProposal } from "@/lib/harnesses";
import { ClockTime } from "@/shared/ClockTime";
import { ListRead } from "@/shared/list-states";
import { PlaceHead } from "@/shared/PlaceHead";
import { harnessCatalogQuery } from "@/shared/queries";
import { ViewsRow } from "@/shared/list-detail";
import { HarnessActions, useStartDraft } from "../author/actions";
import { counted } from "@/lib/remedy";

const LEVEL: Record<string, string> = { must: "Must", "must-not": "Must not" };

/** A row's state beside its title, as a Badge: only what differs from on, reviewed and used. */
function stateOf(e: CatalogEntry): React.ReactNode {
  if (e.problem) return <Badge tone="critical">Can't read</Badge>;
  if (e.state === "muted") return <Badge tone="neutral">Muted</Badge>;
  if (e.state === "off") return <Badge tone="neutral">Off</Badge>;
  if (!e.reviewed) return <Badge tone="critical">Not reviewed</Badge>;
  if (!e.used) return <Badge tone="neutral">Not used</Badge>;
  return null;
}

function LastRun({ e }: { e: CatalogEntry }) {
  if (!e.last_run) return <span className="text-muted-foreground">No runs</span>;
  return <ClockTime at={e.last_run.at} prefix={runWord(e.last_run)} />;
}

/** The catalog's table: a group header row, then its harnesses (SY-40's five columns). */
function CatalogTable({ rows, open, onOpen }: { rows: ReturnType<typeof grouped>; open?: CatalogEntry; onOpen: (e: CatalogEntry) => void }) {
  const frame = useAppFrame();
  // A phone has no room for five columns: each harness is a row, its gates the meta, its sheet
  // holds the rest.
  if (frame.phone) {
    return (
      <div className="flex flex-col gap-6 pb-8">
        {rows.map((g) => (
          <section key={g.id} aria-label={g.title} className="flex flex-col gap-2">
            <SectionHeader level={2} title={g.title} count={g.rows.length} />
            <ul className="rule-box flex flex-col rounded-xl bg-surface-raised py-1">
              {g.rows.map((e) => (
                <ListRow
                  key={`${e.origin.source}:${e.id}`}
                  render={<li />}
                  title={e.title}
                  meta={e.problem ? originWords(e) : gatesWords(e) || "No gates"}
                  badge={stateOf(e)}
                  selected={open === e}
                  onClick={() => onOpen(e)}
                />
              ))}
            </ul>
          </section>
        ))}
      </div>
    );
  }
  return (
    <Table label="Harnesses, by kind" containerClassName="pb-8">
      {/* SY-40's widths: the controls take what's left. */}
      <colgroup>
        <col className="w-48" />
        <col />
        <col className="w-56" />
        <col className="w-72" />
        <col className="w-36" />
      </colgroup>
      <TableHeader>
        <TableRow>
          <TableHead>Harness</TableHead>
          <TableHead>Controls: what it loads, in order</TableHead>
          <TableHead>Gates: must pass to be done</TableHead>
          <TableHead>Supports: relies on, and from where</TableHead>
          <TableHead>Last run</TableHead>
        </TableRow>
      </TableHeader>
      {rows.map((g) => (
        <TableBody key={g.id}>
          <TableRow>
            <TableCell colSpan={5}>
              <SectionHeader level={2} title={g.title} count={g.rows.length} inset />
            </TableCell>
          </TableRow>
          {g.rows.map((e) => (
            <TableRow key={`${e.origin.source}:${e.id}`} selected={open === e} onClick={() => onOpen(e)}>
              <TableCell>
                <span className="flex flex-col gap-1">
                  {/* The row opens on a click anywhere; the title is its button for the keyboard. */}
                  <button
                    type="button"
                    aria-current={open === e ? "true" : undefined}
                    onClick={(ev) => {
                      ev.stopPropagation();
                      onOpen(e);
                    }}
                    className="type-ui hit-area w-fit text-left outline-none underline-offset-2 hover:underline focus-visible:underline focus-visible:ring-2 focus-visible:ring-ring"
                  >
                    {e.title}
                  </button>
                  <span className="flex flex-wrap items-center gap-2">
                    <span className="type-meta text-muted-foreground">{originWords(e)}</span>
                    {stateOf(e)}
                  </span>
                </span>
              </TableCell>
              <TableCell>
                {e.problem ? <span className="text-muted-foreground">—</span> : <TruncatedText lines={2}>{controlsWords(e) || "Nothing here"}</TruncatedText>}
              </TableCell>
              <TableCell>{e.problem ? <span className="text-muted-foreground">—</span> : <TruncatedText lines={2}>{gatesWords(e) || "None"}</TruncatedText>}</TableCell>
              <TableCell>{e.problem ? <span className="text-muted-foreground">—</span> : <TruncatedText lines={2}>{supportsWords(e) || "Nothing"}</TruncatedText>}</TableCell>
              <TableCell><LastRun e={e} /></TableCell>
            </TableRow>
          ))}
        </TableBody>
      ))}
    </Table>
  );
}

/** One harness, opened from its row: where it comes from, its state, and the three columns in full. */
function CatalogSheet({ e, onClose }: { e?: CatalogEntry; onClose: () => void }) {
  const can = e ? blocksIn(e) : [];
  return (
    <DetailSheet
      open={!!e}
      onClose={onClose}
      kind="Harness"
      title={e?.title}
      description={e && (e.problem ? e.id : `${e.id} · v${e.version}`)}
      badge={e && stateOf(e)}
      webPath={e?.origin.kind === "workspace" ? e.origin.path ?? undefined : undefined}
    >
      {e && (
        <>
          {e.problem && (
            <div className="px-4 pt-4">
              <Banner tone="critical" size="compact" title="Can't read this harness" body={e.problem} />
            </div>
          )}
          {/* The diagram draws the copy the gate reads (L4.3, SY-41), so only that copy links to it. */}
          {!e.problem && e.used && (
            <div className="px-4 pt-4">
              <Button variant="secondary" nativeButton={false} render={<Link to="/harnesses" search={{ tab: "diagram", harness: e.id }} />}>
                See the diagram
              </Button>
            </div>
          )}
          <div className="flex flex-wrap gap-2 px-4 pt-4 empty:hidden">
            <HarnessActions e={e} />
          </div>
          <SheetSection title="Where it comes from" defaultOpen>
            <div className="flex flex-col">
              <FieldRow label="Source">{originWords(e)}</FieldRow>
              {e.origin.path && <FieldRow label="File">{e.origin.path}</FieldRow>}
              <FieldRow label="State">{e.state === "on" ? "On" : e.state === "muted" ? "Muted" : "Off"}</FieldRow>
              <FieldRow label="Used by the gate">{e.used ? "Yes" : "No"}</FieldRow>
              <FieldRow label="Reviewed">{e.reviewed ? "Yes" : "No"}</FieldRow>
              <FieldRow label="Can block in">{can.length ? can.join(", ") : "No agent app"}</FieldRow>
            </div>
          </SheetSection>
          {!e.problem && (
            <>
              <SheetSection title="Controls" count={e.controls.length} defaultOpen>
                {e.controls.length === 0 ? (
                  <p className="type-body text-muted-foreground">Nothing in this workspace.</p>
                ) : (
                  <ol className="flex flex-col">
                    {e.controls.map((p, i) => (
                      <ListRow key={p} render={<li />} index={String(i + 1).padStart(2, "0")} title={shortName(p)} meta={p} metaStyle="label" mainRender={<Link to="/library" search={{ file: p }} />} />
                    ))}
                  </ol>
                )}
                {e.gaps > 0 && <p className="type-caption text-muted-foreground">{e.gaps === 1 ? "1 reading" : `${e.gaps} readings`} not found here.</p>}
              </SheetSection>
              <SheetSection title="Gates" count={e.gates.length} defaultOpen>
                <ol className="flex flex-col">
                  {e.gates.map((g) => (
                    <ListRow
                      key={g.id}
                      render={<li />}
                      index={LEVEL[g.level] ?? g.level}
                      title={g.statement}
                      meta={[g.id, g.class === "person" ? "decided by you" : g.class === "judged" ? "a judge" : g.by, g.counts ? null : "not counted"].filter(Boolean).join(" · ")}
                      metaStyle="label"
                    />
                  ))}
                </ol>
              </SheetSection>
              <SheetSection title="Supports" count={e.supports.length}>
                <ul className="flex flex-col">
                  {e.supports.map((s) => (
                    <ListRow key={`${s.kind}:${s.name}`} render={<li />} title={s.kind === "reading" ? shortName(s.name) : s.name} meta={`${s.kind === "reading" ? "Reads" : "Check"} · ${s.from}`} metaStyle="label" />
                  ))}
                </ul>
              </SheetSection>
              <SheetSection title="Agent apps" count={e.surfaces.length}>
                <ul className="flex flex-col">
                  {e.surfaces.map((s) => (
                    <ListRow key={s.surface} render={<li />} title={s.label || s.surface} status={s.can_block ? "Can block" : "Can't block"} />
                  ))}
                </ul>
              </SheetSection>
            </>
          )}
          {e.last_run && (
            <SheetSection title="Last run" defaultOpen>
              <ListRow
                title={<ClockTime at={e.last_run.at} prefix={runWord(e.last_run)} />}
                meta={e.last_run.blocked ?? e.last_run.run}
                metaStyle="label"
                mainRender={<Link to="/harnesses" search={{ tab: "runs", run: e.last_run.run }} />}
              />
            </SheetSection>
          )}
        </>
      )}
    </DetailSheet>
  );
}

/**
 * SY-40's numbers as one line of fact beside the title (canvas v66: no big numerals). Harness
 * count is the title's own; the rest say what is in them and what happened this week.
 */
function factLine(m: ReturnType<typeof metrics>): string {
  const n = (v: number) => v.toLocaleString("en-US");
  return [counted(m.gates, "gate"), `${counted(m.week.runs, "run")} this week`, m.blocked ? `${n(m.blocked)} blocked` : null].filter(Boolean).join(" · ");
}

export function CatalogView({ views, notices, waitingIn, proposed, run }: {
  views: { id: "harnesses" | "runs" | "checkers" | "gates"; label: string; count?: number }[];
  /** What waits on you and the self-test banner, from the Harnesses view. */
  notices: React.ReactNode;
  /** The projects (and the Workspace entry) where decisions wait, one row each. */
  waitingIn: { path: string; title: string; count: number }[];
  /** Harness changes agents proposed, each opening its review. */
  proposed: HarnessProposal[];
  /** A run the address names (a run held for a person's call): its sheet. */
  run?: React.ReactNode;
}) {
  const search = useSearch({ from: "/harnesses" });
  const navigate = useNavigate({ from: "/harnesses" });
  const frame = useAppFrame();
  const q = useQuery(harnessCatalogQuery);
  const c = q.data;
  // SY-40's "New harness" opens an empty draft, led by the chat (SY-44).
  const draft = useStartDraft();
  const show: Show = search.show ?? "all";
  const open = findEntry(c, search.harness, search.from);
  const counts = c ? groupCounts(c) : undefined;
  const pick = (e?: CatalogEntry) => {
    const key = e ? entryKey(e) : undefined;
    void navigate({ search: (prev) => ({ ...prev, harness: key?.harness, from: key?.from, run: undefined }) });
  };
  return (
    <AppFrameColumn>
      <div className="flex flex-col gap-6 pb-16">
        <PlaceHead
          title="Harnesses"
          count={c ? c.entries.length : undefined}
          actions={
            <div className="flex items-center gap-3">
              {/* On a phone the line would squeeze the title; the views carry the counts there. */}
              {c && !frame.phone && <span className="type-caption text-text-label">{factLine(metrics(c))}</span>}
              <Button variant="secondary" loading={draft.busy} disabledReason={draft.error ?? undefined} onClick={() => void draft.start("harness_author_new")}>
                New harness
              </Button>
            </div>
          }
          below={<ViewsRow label="Harnesses' views" views={views} clears={["harness", "from", "run", "proposal", "show"]} />}
        />
        {notices}
        {waitingIn.length > 0 && (
          <AppFrameInset>
            <ul aria-label="Where decisions wait" className="rule-box flex flex-col rounded-xl bg-surface-raised py-1">
              {waitingIn.map((p) => (
                <ListRow
                  key={p.path}
                  render={<li />}
                  leading={<StatusOrb size="sm" state="needs-you" />}
                  title={p.title}
                  status={`${formatNavCount(p.count)} waiting`}
                  mainRender={<Link to="/projects" search={{ project: p.path }} />}
                />
              ))}
            </ul>
          </AppFrameInset>
        )}
        {proposed.length > 0 && (
          <section aria-labelledby="harnesses-proposed" className="flex flex-col gap-2">
            <AppFrameInset><SectionHeader id="harnesses-proposed" title="Proposed by agents" count={proposed.length} /></AppFrameInset>
            <AppFrameInset>
            <ul className="rule-box flex flex-col rounded-xl bg-surface-raised py-1">
              {proposed.map((p) => (
                <ListRow
                  key={p.id}
                  render={<li />}
                  title={<TruncatedText lines={2}>{p.title}</TruncatedText>}
                  meta={<ClockTime at={p.created} />}
                  metaStyle="label"
                  leading={<IconTile size="s" icon="bot" />}
                  status="Review"
                  mainRender={<Link to="/harnesses" search={{ tab: "review", proposal: p.id }} />}
                />
              ))}
            </ul>
            </AppFrameInset>
          </section>
        )}
        <ListRead name="Harnesses" loadingLabel="Reading the harnesses" read={q} empty={!!c && c.entries.length === 0} emptyWords={{ title: "No harnesses in this workspace." }} failedTitle="Couldn't read the harnesses">
          {c && counts && (
            <AppFrameInset>
              <div className="flex flex-col gap-6">
                <FilterChipGroup
                  label="Show"
                  scroll
                  value={show}
                  onValueChange={(v) => void navigate({ search: (prev) => ({ ...prev, show: v === "all" ? undefined : (v as Exclude<Show, "all">) }), replace: true })}
                >
                  <FilterChip value="all" count={counts.all}>All</FilterChip>
                  {GROUP_ORDER.map((g) => (
                    <Fragment key={g}>
                      {counts[g] > 0 && (
                        <FilterChip value={g} count={counts[g]}>
                          {groupWords(g, brand.name).label}
                        </FilterChip>
                      )}
                    </Fragment>
                  ))}
                </FilterChipGroup>
                <CatalogTable rows={grouped(c, show, brand.name)} open={open} onOpen={pick} />
              </div>
            </AppFrameInset>
          )}
        </ListRead>
      </div>
      <CatalogSheet e={run ? undefined : open} onClose={() => pick(undefined)} />
      {run}
    </AppFrameColumn>
  );
}
