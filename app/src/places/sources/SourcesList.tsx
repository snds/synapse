// SY-20, the Sources list (Stage L L2.9; Figma "Synapse — Stage L designs", `8:2428`): every place
// your skills come from, in your order of preference, the workspace first. It opens on the one
// decision waiting (an overlap), then a table: kind, licence, items on, state, updates waiting
// and drift. State is a word in a badge, never colour alone. Filters cut to muted, updates or
// drift. "Connect a source" opens SY-21 over the list.
import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate, useSearch } from "@tanstack/react-router";
import {
  AppFrameColumn, AppFrameInset, Badge, Button, FilterChip, FilterChipGroup, NeedsYou, Table, TableBody, TableCell, TableHead, TableHeader, TableRow,
} from "@unicron/ui";
import { ListRead } from "@/shared/list-states";
import {
  driftWords, itemsOnWords, kindWords, licenceWords, showCounts, shows, sourceName, stateWord, updatesWords, type Show, type SourceRow,
} from "@/lib/sources";
import { ConnectDialog } from "./ConnectDialog";
import { SourcesHead } from "./SourcesHead";
import { sourcesListQuery } from "./queries";

/** A source's state as a badge with its word. */
export function stateBadge(row: Pick<SourceRow, "source">): React.ReactNode {
  const w = stateWord(row);
  return <Badge tone={w === "On" ? "live" : "neutral"}>{w}</Badge>;
}

const SHOW_WORDS: Record<Show, string> = { on: "On", muted: "Muted", updates: "Updates waiting", drift: "Drift" };

export function SourcesList() {
  const search = useSearch({ from: "/sources" });
  const navigate = useNavigate({ from: "/sources" });
  const q = useQuery(sourcesListQuery);
  const l = q.data;
  const [later, setLater] = useState<string | null>(null);
  const overlap = l?.first_overlap && l.first_overlap.id !== later ? l.first_overlap : null;
  const rows = (l?.sources ?? []).filter((r) => shows(r, search.show));
  const counts = l ? showCounts(l.sources) : null;
  const open = (id: string) => void navigate({ search: (prev) => ({ ...prev, source: id, show: undefined }) });
  const connect = (on: boolean) => void navigate({ search: (prev) => ({ ...prev, connect: on ? true : undefined }) });

  return (
    <AppFrameColumn>
      <div className="flex flex-col gap-6 pb-16">
        <SourcesHead
          title="Sources"
          meta="Where your skills, rules and tools come from. Your workspace is first."
          actions={<Button onClick={() => connect(true)}>Connect a source</Button>}
          waiting={!overlap}
        />
        {overlap && (
          <AppFrameInset>
            <NeedsYou look="card"
              title={`Needs you // ${l!.overlaps_open === 1 ? "1 overlap" : `${l!.overlaps_open} overlaps`}`}
              body={`${overlap.sources.length} copies of ${overlap.name} do the same job: ${overlap.sources.join(", ")}. Choose the one agents load.`}
              action={
                <Button variant="default" onClick={() => void navigate({ search: (prev) => ({ ...prev, tab: "overlaps", overlap: overlap.id }) })}>
                  Resolve
                </Button>
              }
              secondaryAction={<Button variant="secondary" onClick={() => setLater(overlap.id)}>Later</Button>}
              announce={false}
            />
          </AppFrameInset>
        )}
        <ListRead
          name="Sources"
          loadingLabel="Reading your sources"
          read={q}
          empty={!!l && l.sources.length === 0}
          emptyWords={{ title: "No sources connected.", actionLabel: "Connect a source", onAction: () => connect(true) }}
          failedTitle="Couldn't read your sources"
        >
          {l && counts && (
            <AppFrameInset>
              <div className="flex flex-col gap-6">
                <FilterChipGroup
                  label="Show"
                  scroll
                  value={search.show ?? "all"}
                  onValueChange={(v) => void navigate({ search: (prev) => ({ ...prev, show: v === "all" ? undefined : (v as Show) }), replace: true })}
                >
                  <FilterChip value="all" count={counts.all}>All</FilterChip>
                  {(Object.keys(SHOW_WORDS) as Show[]).map((s) => (
                    <FilterChip key={s} value={s} count={counts[s]}>{SHOW_WORDS[s]}</FilterChip>
                  ))}
                </FilterChipGroup>
                <Table label="Sources, in your order" selectable>
                  <TableHeader>
                    <TableRow>
                      <TableHead>Source // in your order</TableHead>
                      <TableHead>Kind</TableHead>
                      <TableHead>Licence</TableHead>
                      <TableHead>Items on</TableHead>
                      <TableHead>State</TableHead>
                      <TableHead>Updates</TableHead>
                      <TableHead>Drift</TableHead>
                    </TableRow>
                  </TableHeader>
                  <TableBody>
                    {rows.map((r) => (
                      <TableRow key={r.source.id} onClick={() => open(r.source.id)}>
                        <TableCell>
                          {/* The row opens on a click anywhere; the name is its button for the keyboard. */}
                          <button
                            type="button"
                            onClick={(e) => {
                              e.stopPropagation();
                              open(r.source.id);
                            }}
                            className="type-ui text-left outline-none underline-offset-2 hover:underline focus-visible:underline focus-visible:ring-2 focus-visible:ring-ring [overflow-wrap:anywhere]"
                          >
                            {sourceName(r)}
                          </button>
                        </TableCell>
                        <TableCell>{kindWords(r.source.kind)}</TableCell>
                        <TableCell>{licenceWords(r)}</TableCell>
                        <TableCell>{itemsOnWords(r)}</TableCell>
                        <TableCell>{stateBadge(r)}</TableCell>
                        <TableCell>{r.source.error ? "Can't list it" : updatesWords(r.updates)}</TableCell>
                        <TableCell>{driftWords(r)}</TableCell>
                      </TableRow>
                    ))}
                  </TableBody>
                </Table>
              </div>
            </AppFrameInset>
          )}
        </ListRead>
      </div>
      {search.connect && <ConnectDialog rows={l?.sources ?? []} onClose={() => connect(false)} />}
    </AppFrameColumn>
  );
}
