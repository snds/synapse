// SY-20, the Sources list (Stage L L2.9; Figma "Synapse — Stage L designs", `8:2428`): every place
// your skills come from, in your order of preference, the workspace first. It opens on the one
// decision waiting (an overlap), then a table: kind, licence, items on, state, updates waiting
// and drift. State is a word in a badge, never colour alone. Filters cut to muted, updates or
// drift. "Connect a source" opens SY-21 over the list.
import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate, useSearch } from "@tanstack/react-router";
import {
  AppFrameColumn, AppFrameInset, Badge, Button, FilterChip, FilterChipGroup, NeedsYou, StatusOrb, Table, useAppFrame, TableBody, TableCell, TableHead, TableHeader, TableRow,
} from "@unicron/ui";
import { ListRead } from "@/shared/list-states";
import {
  itemsOnWords, kindWords, licenceWords, showCounts, shows, sourceName, sourceStatus, stateWord, type Show, type SourceRow,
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
  const frame = useAppFrame();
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
          // On a phone the line would squeeze the title; the views say what the place holds.
          meta={frame.phone ? undefined : "Where your skills, rules and tools come from. Your workspace is first."}
          actions={<Button variant="secondary" onClick={() => connect(true)}>Connect a source</Button>}
          waiting={!overlap}
        />
        {overlap && (
          <AppFrameInset>
            <NeedsYou look="card"
              title={`Needs you · ${l!.overlaps_open === 1 ? "1 overlap" : `${l!.overlaps_open} overlaps`}`}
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
                {/* Canvas v66: the source (its name, then where it is read from), its licence, how
                    much of it is in use, and one status that says what most needs a look. */}
                <Table label="Sources, in your order" selectable>
                  <TableHeader>
                    <TableRow>
                      <TableHead>Source · in your order</TableHead>
                      <TableHead>Licence</TableHead>
                      <TableHead>In use</TableHead>
                      <TableHead>Status</TableHead>
                    </TableRow>
                  </TableHeader>
                  <TableBody>
                    {rows.map((r) => {
                      const status = sourceStatus(r);
                      return (
                        <TableRow key={r.source.id} onClick={() => open(r.source.id)}>
                          <TableCell>
                            <span className="flex min-w-0 flex-col">
                              {/* The row opens on a click anywhere; the name is its button for the keyboard. */}
                              <button
                                type="button"
                                onClick={(e) => {
                                  e.stopPropagation();
                                  open(r.source.id);
                                }}
                                className="type-ui self-start text-left text-primary-text underline decoration-current/40 underline-offset-[3px] outline-none hover:decoration-current focus-visible:ring-2 focus-visible:ring-ring [overflow-wrap:anywhere]"
                              >
                                {sourceName(r)}
                              </button>
                              <span className="type-caption truncate font-mono text-text-label" title={r.source.location}>
                                {kindWords(r.source.kind)} · {r.source.location}
                              </span>
                            </span>
                          </TableCell>
                          <TableCell>{licenceWords(r)}</TableCell>
                          <TableCell><span className="whitespace-nowrap tabular-nums">{itemsOnWords(r)}</span></TableCell>
                          <TableCell>
                            <span className="flex items-center gap-1.5 whitespace-nowrap">
                              <StatusOrb size="xs" tooltip={false} state={status.mark} />
                              {status.words}
                            </span>
                          </TableCell>
                        </TableRow>
                      );
                    })}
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
