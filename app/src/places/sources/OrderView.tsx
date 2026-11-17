// SY-23, the order of preference (Stage L L2.9; Figma `8:9651`): which source's copy agents use
// first, one ranked list per kind. The first one wins; the rest are fallbacks. Drag a row, or use
// its Up and Down buttons; the workspace stays first. The right column says what saving would
// change: the names whose copy would come from another source. "Save order" saves one proposal
// (`switches::order_kind`).
import { useEffect, useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate, useSearch } from "@tanstack/react-router";
import { AppFrameColumn, AppFrameInset, Badge, Button, FieldRow, FilterChip, FilterChipGroup, IconButton, ListRow, SectionHeader } from "@unicron/ui";
import { ListRead } from "@/shared/list-states";
import {
  ORDER_KINDS, countWords, isWorkspace, kindWords, moveId, onOf, orderEffect, orderFor, sourceName, type OrderKind,
} from "@/lib/sources";
import { SourcesHead } from "./SourcesHead";
import { kindItemsQuery, sourcesListQuery, usePropose } from "./queries";

const KIND_TABS: Record<OrderKind, string> = { skill: "Skills", harness: "Harnesses", rule: "Rules" };

export function OrderView() {
  const search = useSearch({ from: "/sources" });
  const navigate = useNavigate({ from: "/sources" });
  const kind: OrderKind = search.kind ?? "skill";
  const q = useQuery(sourcesListQuery);
  const rows = useMemo(() => (q.data ? orderFor(q.data.sources, kind) : []), [q.data, kind]);
  const saved = rows.map((r) => r.source.id);
  const [ids, setIds] = useState<string[]>(saved);
  const [dragging, setDragging] = useState<string | null>(null);
  const savedKey = saved.join(" ");
  // A new kind, or a saved order read back, starts the list again.
  useEffect(() => setIds(savedKey ? savedKey.split(" ") : []), [savedKey]);
  const pinned = rows[0] && isWorkspace(rows[0]) ? 1 : 0;
  const items = useQuery(kindItemsQuery(kind)).data ?? [];
  const effect = orderEffect(items, saved, ids);
  const changed = ids.join(" ") !== savedKey;
  const propose = usePropose();
  const byId = new Map(rows.map((r) => [r.source.id, r]));
  const move = (id: string, by: number) => setIds((now) => moveId(now, id, by, pinned));

  return (
    <AppFrameColumn>
      <div className="flex flex-col gap-6 pb-16">
        <SourcesHead
          title="Order of preference"
          meta="Which source agents use first, by kind."
          actions={
            <Button disabled={!changed} disabledReason={!changed ? "Move a source first." : undefined} loading={propose.isPending} onClick={() => propose.mutate({ method: "sources_order", params: { kind, ids } })}>
              Save order
            </Button>
          }
        />
        <ListRead name="Sources" loadingLabel="Reading your sources" read={q} empty={rows.length === 0} emptyWords={{ title: "No sources connected." }} failedTitle="Couldn't read your sources">
          <AppFrameInset>
            <div className="flex flex-col gap-6">
              <FilterChipGroup label="Kind" value={kind} onValueChange={(k) => void navigate({ search: (prev) => ({ ...prev, kind: k === "skill" ? undefined : (k as OrderKind) }), replace: true })}>
                {ORDER_KINDS.map((k) => (
                  <FilterChip key={k} value={k}>{KIND_TABS[k]}</FilterChip>
                ))}
              </FilterChipGroup>
              <div className="grid grid-cols-1 gap-8 xl:grid-cols-[minmax(0,1fr)_22rem]">
                <section aria-labelledby="order-list" className="flex flex-col">
                  <SectionHeader id="order-list" title={`${KIND_TABS[kind]} // first one wins`} count={ids.length} level={2} />
                  <ol className="flex flex-col">
                    {ids.map((id, n) => {
                      const r = byId.get(id);
                      if (!r) return null;
                      const was = saved.indexOf(id);
                      const fixed = n < pinned;
                      const on = onOf(r, kind);
                      return (
                        <ListRow
                          key={id}
                          render={
                            <li
                              draggable={!fixed}
                              onDragStart={() => setDragging(id)}
                              onDragEnd={() => setDragging(null)}
                              onDragOver={(e) => {
                                if (!dragging || dragging === id || n < pinned) return;
                                e.preventDefault();
                                setIds((now) => moveId(now, dragging, n - now.indexOf(dragging), pinned));
                              }}
                            />
                          }
                          selected={dragging === id || (changed && was !== n)}
                          index={String(n + 1).padStart(2, "0")}
                          title={sourceName(r)}
                          meta={[
                            fixed ? "Pinned first" : kindWords(r.source.kind),
                            on ? `${countWords(on, kind)} on` : "Nothing on yet",
                            was !== n && changed ? `Moving ${was > n ? "up" : "down"} from ${String(was + 1).padStart(2, "0")}` : null,
                          ].filter(Boolean).join(" // ")}
                          metaStyle="label"
                          status={fixed ? <Badge tone="neutral">Pinned</Badge> : r.source.muted ? <Badge tone="neutral">Muted</Badge> : undefined}
                          action={
                            fixed ? undefined : (
                              <span className="flex gap-1">
                                <IconButton icon="arrow--up" label={`Move ${id} up`} disabled={n <= pinned} onClick={() => move(id, -1)} />
                                <IconButton icon="arrow--down" label={`Move ${id} down`} disabled={n === ids.length - 1} onClick={() => move(id, 1)} />
                              </span>
                            )
                          }
                        />
                      );
                    })}
                  </ol>
                  <p className="type-caption pt-4 text-text-secondary">Drag a row, or use its arrows. Your workspace stays first.</p>
                </section>
                <aside aria-labelledby="order-effect" className="flex flex-col">
                  <SectionHeader id="order-effect" title="If you save this order" count={changed ? effect.switched.length : 0} level={2} />
                  {!changed && <p className="type-body text-text-secondary">Move a source to see what changes.</p>}
                  {changed && effect.switched.map((s) => (
                    <FieldRow key={s.name} label={s.name} size="stacked">{`Agents load it from ${s.to} instead of ${s.from}.`}</FieldRow>
                  ))}
                  {changed && (
                    <FieldRow label="Everything else" size="stacked">
                      {effect.same === 0 ? "Nothing else changes." : `${countWords(effect.same, kind)} come from the same source either way.`}
                    </FieldRow>
                  )}
                  {changed && (
                    <div className="pt-4">
                      <Button variant="outline" onClick={() => setIds(saved)}>Undo the move</Button>
                    </div>
                  )}
                </aside>
              </div>
            </div>
          </AppFrameInset>
        </ListRead>
      </div>
    </AppFrameColumn>
  );
}
