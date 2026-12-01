// SY-24, Overlaps (Stage L L2.9; Figma `8:10017`): one cluster at a time. Its copies side by side,
// ranked by your order and then by evidence, the one agents load today marked. The signals that
// matched sit below. The one yellow block is the recommendation with the four outcomes as chips.
// Nothing merges by itself (D233): "Keep first" saves a proposal (a preference list and the others
// switched off); "Combine" opens the chat scoped to the cluster (L2.8), whose draft becomes one
// proposal; a copy's own "Switch off" is a proposal too. "Find overlaps" runs the detector again
// over every source's last listing; each person's decision is carried.
import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate, useSearch } from "@tanstack/react-router";
import {
  AppFrameColumn, AppFrameInset, Badge, Banner, Button, FilterChip, FilterChipGroup, ListRow, NeedsYou, SectionHeader, Table, TableBody, TableCell, TableHead,
  TableHeader, TableRow, Tile, toast,
} from "@unicron/ui";
import { api } from "@/lib/engine";
import { errorText } from "@/lib/approvals";
import { canCombine, type OverlapRecord } from "@/lib/combine";
import {
  OUTCOMES, clusterState, clusterTitle, evidenceLines, inUse, matchWords, memberName, outcomeWords, signalWords, type Cluster, type Outcome, type OverlapsAnswer,
} from "@/lib/sources";
import { ClockTime } from "@/shared/ClockTime";
import { ListRead } from "@/shared/list-states";
import { useCombine } from "@/shared/combine";
import { useOpenPeek } from "@/shared/peek/open";
import { SourcesHead } from "./SourcesHead";
import { overlapsQuery, usePropose } from "./queries";

function Candidates({ c }: { c: Cluster }) {
  const propose = usePropose();
  return (
    <ol className="grid grid-cols-1 gap-4 lg:grid-cols-3" aria-label="Copies, ranked">
      {c.overlap.members.map((m, n) => {
        const first = n === 0;
        return (
          <li key={`${m.item.source}:${m.item.path}`}>
            {/* G12 Candidate Card isn't in this Unicron build yet: a Tile holds the same parts. */}
            <Tile edge={first ? "primary" : "none"} selected={first}>
              <div className="flex h-full flex-col gap-3 p-4">
              <span className="flex items-start gap-3">
                <span className="type-display-sm" aria-label={`Rank ${n + 1}`}>{String(n + 1).padStart(2, "0")}</span>
                <span className="flex flex-1 flex-col gap-0.5">
                  <span className="type-ui">{memberName(m)}</span>
                  <span className="type-meta text-text-secondary [overflow-wrap:anywhere]">{m.item.source}</span>
                </span>
                {inUse(c, m) && <Badge tone="live">In use</Badge>}
              </span>
              <ul className="type-caption flex flex-col gap-1">
                {evidenceLines(m).map((l) => <li key={l}>{l}</li>)}
              </ul>
              {!first && (
                <span>
                  <Button
                    variant="secondary"
                    loading={propose.isPending}
                    onClick={() => propose.mutate({ method: "sources_switch", params: { source: m.item.source, item: m.item.path, set: "off" } })}
                  >
                    Switch off
                  </Button>
                </span>
              )}
              </div>
            </Tile>
          </li>
        );
      })}
    </ol>
  );
}

function Recommendation({ c }: { c: Cluster }) {
  const o = c.overlap;
  const [shown, setShown] = useState<Outcome>(o.recommendation.outcome);
  const queries = useQueryClient();
  const drafting = useCombine();
  const openPeek = useOpenPeek();
  const keep = useMutation({
    mutationFn: () => api<{ proposal: { id: string; title: string } | null }>("sources_keep_first", { id: o.id }),
    onSuccess: (r) => {
      void queries.invalidateQueries({ queryKey: ["sources"] });
      void queries.invalidateQueries({ queryKey: ["proposals"] });
      if (r.proposal) toast(`Saved for review: ${r.proposal.title}.`, { action: { label: "Review", onClick: () => openPeek("proposal", r.proposal!.id) } });
    },
    onError: (e) => toast.error(errorText(e)),
  });
  const recommended = shown === o.recommendation.outcome;
  const moved = clusterState(o);
  const combinable = canCombine(o as unknown as OverlapRecord);
  const action = (() => {
    if (moved) return o.proposal ? <Button variant="default" onClick={() => openPeek("proposal", o.proposal!)}>Review the proposal</Button> : undefined;
    switch (shown) {
      case "combine":
        return (
          <Button variant="default" disabled={!combinable} disabledReason={combinable ? undefined : "Rules that disagree are never combined."} loading={drafting.busy === o.id} onClick={() => drafting.combine(o as unknown as OverlapRecord)}>
            Draft the combined item
          </Button>
        );
      case "keep-first":
      case "retire":
        return <Button variant="default" loading={keep.isPending} onClick={() => keep.mutate()}>Keep the first</Button>;
      case "split-triggers":
        return undefined;
    }
  })();
  const body =
    moved ? `${moved}${o.proposal ? `: proposal ${o.proposal}` : ""}.`
    : recommended ? o.recommendation.reason
    : shown === "split-triggers" ? "Keep both and give each its own triggers. Edit each item's triggers in the Workspace."
    : shown === "combine" ? "Draft one item that takes the best of each copy, quoting what it takes."
    : shown === "retire" ? "Keep the first and switch the others off."
    : "Agents load the first copy. The others are switched off.";
  return (
    <section aria-labelledby="overlap-recommendation" className="flex flex-col gap-3">
      <FilterChipGroup label="Outcomes" value={shown} onValueChange={(v) => setShown(v as Outcome)}>
        {OUTCOMES.map((x) => <FilterChip key={x} value={x}>{outcomeWords(x)}</FilterChip>)}
      </FilterChipGroup>
      <NeedsYou look="card"
        id="overlap-recommendation"
        title={`${recommended ? "Recommended" : "Option"} // ${outcomeWords(shown)}`}
        body={body}
        action={action}
        secondaryAction={!moved && shown === "combine" ? <Button variant="secondary" loading={keep.isPending} onClick={() => keep.mutate()}>Keep first only</Button> : undefined}
        announce={false}
      />
      {keep.isError && <Banner tone="critical" size="compact" title="Not saved" body={errorText(keep.error)} />}
    </section>
  );
}

function Signals({ c }: { c: Cluster }) {
  return (
    <section aria-labelledby="overlap-signals" className="flex flex-col">
      <SectionHeader id="overlap-signals" title="Signals that matched" count={`${c.why.length} of 5`} level={2} />
      <Table label="Signals that matched">
        <TableHeader>
          <TableRow>
            <TableHead>Signal</TableHead>
            <TableHead>Match</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          {c.why.map((s) => (
            <TableRow key={s.signal}>
              <TableCell>{signalWords(s.signal)}</TableCell>
              <TableCell><span className="[overflow-wrap:anywhere]">{matchWords(s)}</span></TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
      {c.clash && (
        <div className="flex flex-col gap-1 pt-4">
          <SectionHeader title="The lines that disagree" level={3} />
          <p className="type-body">{c.clash[0]}</p>
          <p className="type-body">{c.clash[1]}</p>
        </div>
      )}
    </section>
  );
}

export function OverlapsView() {
  const search = useSearch({ from: "/sources" });
  const navigate = useNavigate({ from: "/sources" });
  const queries = useQueryClient();
  const q = useQuery(overlapsQuery);
  const a: OverlapsAnswer | undefined = q.data;
  const clusters = a?.report.clusters ?? [];
  const run = useMutation({
    mutationFn: () => api<OverlapsAnswer>("sources_overlaps_run"),
    onSuccess: (r) => {
      queries.setQueryData(overlapsQuery.queryKey, r);
      void queries.invalidateQueries({ queryKey: ["sources", "list"] });
    },
    onError: (e) => toast.error(errorText(e)),
  });
  const open = clusters.find((c) => c.overlap.id === search.overlap) ?? clusters.find((c) => c.overlap.state === "open") ?? clusters[0];
  const n = open ? clusters.indexOf(open) + 1 : 0;

  return (
    <AppFrameColumn>
      <div className="flex flex-col gap-6 pb-16">
        <SourcesHead
          overline={open ? `Sources // overlaps // ${n} of ${clusters.length}` : "Sources // overlaps"}
          title={open ? clusterTitle(open.overlap) : "Overlaps"}
          meta={a?.at ? <>Ranked by your order, then by evidence. <ClockTime at={a.at} prefix="Found" /></> : "Ranked by your order, then by evidence."}
          actions={<Button variant="secondary" loading={run.isPending} onClick={() => run.mutate()}>Find overlaps</Button>}
          waiting={false}
        />
        <ListRead
          name="Overlaps"
          loadingLabel="Reading the overlaps"
          read={q}
          empty={clusters.length === 0}
          emptyWords={{ title: a?.at ? "No overlaps." : "Not looked for yet.", actionLabel: "Find overlaps", onAction: () => run.mutate() }}
          failedTitle="Couldn't read the overlaps"
        >
          {open && (
            <AppFrameInset>
              <div className="flex flex-col gap-8">
                {clusters.length > 1 && (
                  <ul className="flex flex-col" aria-label="Every overlap">
                    {clusters.map((c) => (
                      <ListRow
                        key={c.overlap.id}
                        render={<li />}
                        selected={c === open}
                        title={clusterTitle(c.overlap)}
                        meta={c.overlap.members.map((m) => m.item.source).join(" // ")}
                        metaStyle="label"
                        status={clusterState(c.overlap) ?? outcomeWords(c.overlap.recommendation.outcome)}
                        onClick={() => void navigate({ search: (prev) => ({ ...prev, overlap: c.overlap.id }), replace: true })}
                      />
                    ))}
                  </ul>
                )}
                <Candidates c={open} />
                <div className="grid grid-cols-1 gap-8 xl:grid-cols-2">
                  <Signals c={open} />
                  <Recommendation key={open.overlap.id} c={open} />
                </div>
                {a && a.report.notes.length > 0 && <p className="type-caption text-text-secondary">{a.report.notes.slice(0, 3).join(" ")}</p>}
              </div>
            </AppFrameInset>
          )}
        </ListRead>
      </div>
    </AppFrameColumn>
  );
}
