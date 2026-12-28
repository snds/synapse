// SY-22, a source's page (Stage L L2.9; Figma `8:6618`): what a source holds, and taking only what
// you need. The tree comes first, grouped by the source's own categories (or its plugins), with a
// switch on every item and every group; a switch copies nothing, and each press saves a proposal.
// Each line shows its licence and the commit it is pinned at when adopted. A muted source's items
// show as muted: visible, switchable, never live. The right column holds lock and drift for the
// whole source, the listener, and the mute switch. Adopting (a copy) is the primary action: it
// opens the adopt gate (SY-26) for the chosen item.
import { Fragment, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import {
  AppFrameColumn, AppFrameInset, Badge, Banner, Button, ConfirmDialog, FieldRow, SectionHeader, Switch, Table, TableBody, TableCell, TableHead, TableHeader,
  TableRow, ToggleRow, toast,
} from "@unicron/ui";
import { api } from "@/lib/engine";
import { errorText } from "@/lib/approvals";
import { openAdoptGate } from "@/lib/adopt";
import {
  driftActions, entryTitle, everyWords, groupOn, itemOn, kindWords, short, sourceName, switchAsk, tree, type IndexItem, type TreeLine,
} from "@/lib/sources";
import { ClockTime } from "@/shared/ClockTime";
import { PlaceHead } from "@/shared/PlaceHead";
import { ListRead } from "@/shared/list-states";
import type { SourcePin } from "@/generated/SourcePin";
import { stateBadge } from "./SourcesList";
import { sourceQuery, usePropose } from "./queries";
import { counted } from "@/lib/remedy";

/** An item's word beside its switch: On, Off or Muted (on, in a muted source). */
function itemBadge(item: IndexItem): React.ReactNode {
  if (item.state === "muted") return <Badge tone="neutral">Muted</Badge>;
  return <Badge tone={item.state === "on" ? "live" : "neutral"}>{item.state === "on" ? "On" : "Off"}</Badge>;
}

export function SourceDetail({ id }: { id: string }) {
  const navigate = useNavigate({ from: "/sources" });
  const queries = useQueryClient();
  const q = useQuery(sourceQuery(id));
  const d = q.data;
  const propose = usePropose();
  const [chosen, setChosen] = useState<string | null>(null);
  const [revert, setRevert] = useState<SourcePin | null>(null);
  const refresh = useMutation({
    mutationFn: () => api<{ refreshed: { source: string; items?: number; error?: string }[] }>("sources_refresh", { source: id }),
    onSuccess: (r) => {
      void queries.invalidateQueries({ queryKey: ["sources"] });
      const e = r.refreshed[0]?.error;
      if (e) toast.error(e);
      else toast(`Listed ${id} again.`);
    },
    onError: (e) => toast.error(errorText(e)),
  });
  const takeBack = useMutation({
    mutationFn: (p: SourcePin) => api("adopt_revert", { source: id, item: p.item }),
    onSuccess: () => {
      void queries.invalidateQueries({ queryKey: ["sources"] });
      void queries.invalidateQueries({ queryKey: ["proposals"] });
      toast("Taken back. The workspace is as it was before the adoption.");
      setRevert(null);
    },
  });

  const items = d?.items ?? [];
  const pins = new Map((d?.pins ?? []).map((p) => [p.item, p]));
  const lines = tree(items);
  const muted = !!d?.row.source.muted;
  const workspace = d?.row.source.kind === "workspace";
  const flip = (line: TreeLine, on: boolean) => propose.mutate({ method: "sources_switch", params: switchAsk(id, line, on) });
  const first = d?.inbox[0];
  const needDrift = (d?.drift ?? []).filter((x) => x.kind !== "kept" && x.kind !== "disconnected");

  return (
    <AppFrameColumn>
      <div className="flex flex-col gap-6 pb-16">
        <PlaceHead
          overline={`Sources · ${id}`}
          title={d ? sourceName(d.row) : id}
          meta={d ? `${kindWords(d.row.source.kind)} · ${d.row.source.on} of ${counted(d.row.source.items, "item")} on. A switch copies nothing.` : undefined}
          status={d ? stateBadge(d.row) : undefined}
          actions={
            <div className="flex flex-wrap gap-2">
              <Button variant="secondary" onClick={() => void navigate({ search: (prev) => ({ ...prev, source: undefined }) })}>All sources</Button>
              {!workspace && (
                <Button variant="secondary" loading={refresh.isPending} onClick={() => refresh.mutate()}>List again</Button>
              )}
              {!workspace && (
                <Button disabled={!chosen} disabledReason={!chosen ? "Choose an item in the tree first." : undefined} onClick={() => chosen && openAdoptGate({ source: id, item: chosen })}>
                  {chosen ? "Adopt 1 selected" : "Adopt"}
                </Button>
              )}
            </div>
          }
        />
        <ListRead name="Items" loadingLabel={`Reading ${id}`} read={q} empty={!!d && items.length === 0} emptyWords={{ title: "Nothing listed yet.", actionLabel: workspace ? undefined : "List it", onAction: workspace ? undefined : () => refresh.mutate() }} failedTitle={`Couldn't read ${id}`}>
          {d && (
            <AppFrameInset>
              {d.row.source.error && <Banner tone="critical" size="compact" title="Its last listing failed" body={`${d.row.source.error} These are the items it held before.`} />}
              <div className="grid grid-cols-1 gap-8 xl:grid-cols-[minmax(0,1fr)_20rem]">
                <Table label={`${id}'s items`} selectable>
                  <TableHeader>
                    <TableRow>
                      <TableHead>Item · on or off</TableHead>
                      <TableHead>Licence</TableHead>
                      <TableHead>Locked at</TableHead>
                    </TableRow>
                  </TableHeader>
                  <TableBody>
                    {lines.map((line) => {
                      if (line.type === "group") {
                        const on = groupOn(line, d.switches, items);
                        return (
                          <TableRow key={`g:${line.key}`}>
                            <TableCell>
                              <span className="flex items-center gap-3">
                                <span className="type-ui flex-1 [overflow-wrap:anywhere]">{line.name}</span>
                                <Badge tone="neutral">{`${line.on} of ${line.total} on`}</Badge>
                                <Switch aria-label={`${line.name}: ${on ? "on" : "off"}`} checked={on} onCheckedChange={(next: boolean) => flip(line, next)} />
                              </span>
                            </TableCell>
                            <TableCell>—</TableCell>
                            <TableCell>—</TableCell>
                          </TableRow>
                        );
                      }
                      const i = line.item;
                      const pin = pins.get(i.path);
                      return (
                        <TableRow key={i.path} selected={chosen === i.path} onClick={() => setChosen(chosen === i.path ? null : i.path)}>
                          <TableCell>
                            <span className={`flex items-center gap-3 ${line.level ? "pl-6" : ""}`}>
                              <button
                                type="button"
                                aria-pressed={chosen === i.path}
                                onClick={(e) => {
                                  e.stopPropagation();
                                  setChosen(chosen === i.path ? null : i.path);
                                }}
                                className="type-ui flex-1 text-left outline-none underline-offset-2 hover:underline focus-visible:underline focus-visible:ring-2 focus-visible:ring-ring [overflow-wrap:anywhere]"
                              >
                                {i.name}
                              </button>
                              {i.kind === "hook" || i.kind === "mcp-server" ? <Badge tone="warning">Asks consent</Badge> : itemBadge(i)}
                              <span onClick={(e) => e.stopPropagation()}>
                                <Switch aria-label={`${i.name}: ${itemOn(i) ? "on" : "off"}`} checked={itemOn(i)} onCheckedChange={(next: boolean) => flip(line, next)} />
                              </span>
                            </span>
                          </TableCell>
                          <TableCell>{pin?.licence ?? "—"}</TableCell>
                          <TableCell>{pin ? short(pin.commit ?? pin.version ?? pin.hash) : "—"}</TableCell>
                        </TableRow>
                      );
                    })}
                  </TableBody>
                </Table>

                <aside aria-label="Lock and drift" className="flex flex-col">
                  <SectionHeader title="Lock and drift" level={2} />
                  <FieldRow label="Read at">{d.row.source.commit ? short(d.row.source.commit) : d.row.source.version ?? "—"}</FieldRow>
                  <FieldRow label="Adopted">{d.pins.length ? `${d.pins.length} pinned` : "Nothing adopted"}</FieldRow>
                  <FieldRow label="Drift">{needDrift.length ? `${needDrift.length} to look at` : "None since pinned"}</FieldRow>
                  {!workspace && (
                    <FieldRow label="Listener">
                      {d.row.every === "off" ? "Off" : everyWords(d.row.every)}
                      {d.row.last_checked && <> · <ClockTime at={d.row.last_checked} prefix="last" /></>}
                    </FieldRow>
                  )}
                  {d.row.check_error && <FieldRow label="Last check failed">{d.row.check_error}</FieldRow>}
                  {first && <FieldRow label="Update waiting">{`${entryTitle(first)}${d.inbox.length > 1 ? ` (+${d.inbox.length - 1})` : ""}`}</FieldRow>}
                  {!workspace && (
                    <ToggleRow
                      label="Mute this source"
                      description={muted ? "Agents load nothing from it." : "Agents stop loading it."}
                      checked={muted}
                      onCheckedChange={(next: boolean) => propose.mutate({ method: "sources_mute", params: { source: id, muted: next } })}
                    />
                  )}
                </aside>
              </div>

              {d.drift.length > 0 && (
                <section aria-labelledby="source-drift" className="mt-8 flex flex-col gap-2">
                  <SectionHeader id="source-drift" title="Drift" count={d.drift.length} level={2} />
                  {d.drift.map((x) => (
                    <FieldRow
                      key={`${x.kind}:${x.item}`}
                      label={x.path ?? x.item}
                      description={x.summary}
                      action={
                        <span className="flex gap-2">
                          {driftActions(x).map((a) => (
                            <Button
                              key={a}
                              variant="secondary"
                              loading={propose.isPending}
                              onClick={() => propose.mutate({ method: a === "keep" ? "sources_drift_keep" : "sources_drift_put_back", params: { source: id, item: x.item } })}
                            >
                              {a === "keep" ? "Keep the edits" : "Put back"}
                            </Button>
                          ))}
                        </span>
                      }
                    />
                  ))}
                </section>
              )}

              {d.pins.length > 0 && (
                <section aria-labelledby="source-pins" className="mt-8 flex flex-col gap-2">
                  <SectionHeader id="source-pins" title="Adopted" count={d.pins.length} level={2} />
                  {d.pins.map((p) => (
                    <Fragment key={p.item}>
                      <FieldRow
                        label={p.path ?? p.item}
                        description={`${p.mode === "link" ? "Linked" : "Copied"} ${p.adopted} · ${p.licence} · ${short(p.commit ?? p.version ?? p.hash)}`}
                        action={<Button variant="secondary" onClick={() => setRevert(p)}>Take back</Button>}
                      />
                    </Fragment>
                  ))}
                </section>
              )}
            </AppFrameInset>
          )}
        </ListRead>
      </div>
      <ConfirmDialog
        open={!!revert}
        onOpenChange={(o) => {
          if (!o) setRevert(null);
        }}
        title={revert ? `Take back ${revert.item}?` : "Take back"}
        description="Every file it wrote goes back as it was, and its pin leaves sources.lock."
        confirmLabel="Take back"
        tone="destructive"
        error={takeBack.isError ? errorText(takeBack.error) : undefined}
        onConfirm={() => (revert ? takeBack.mutateAsync(revert) : undefined)}
      />
    </AppFrameColumn>
  );
}
