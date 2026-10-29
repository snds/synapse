import { useQuery } from "@tanstack/react-query";
import { useNavigate, useSearch } from "@tanstack/react-router";
import { Badge, Icon, Skeleton, Tabs, TabsList, TabsTrigger, cn } from "@unicron/ui";
import { toast } from "sonner";
import { DetailSheet, Fact, MoreList, SheetSection } from "@/components/DetailSheet";
import { Page, PaneBar, SampleTag } from "@/components/Page";
import { useWhen } from "@/components/settings/region-prefs";
import type { Override } from "@/generated/Override";
import type { OverrideEvent } from "@/generated/OverrideEvent";
import { IN_APP, openUrl, overridesQuery, SOURCE } from "@/lib/engine";
import { eventWords, gateLabel, whoLine } from "@/lib/overrides";

/**
 * History: what happened outside the workspace's own files that's worth keeping track of. First,
 * Sean's gate overrides (workspace decision-gate-override-by-sean): each one he typed, confirmed and
 * signed, with his words, its files and its commit; and this device's receipts of overrides used or refused.
 */
export function HistoryView() {
  const { override, tab } = useSearch({ from: "/history" });
  const navigate = useNavigate();
  const set = (s: { override?: string; tab?: "device" }) => void navigate({ to: "/history", search: s });
  const q = useQuery(overridesQuery);
  const when = useWhen();
  const d = q.data;
  const open = d?.overrides.find((o) => o.id === override);
  return (
    <Page place="history">
      <OverrideSheet o={open} onClose={() => set({ tab })} />
      <PaneBar className="items-stretch gap-3 px-6">
        <Tabs value={tab ?? "overrides"} onValueChange={(v) => set({ tab: v === "device" ? "device" : undefined })}>
          <TabsList variant="line" size="fill">
            <TabsTrigger value="overrides">
              Gate overrides <span className="tabular-nums">{d?.overrides.length ?? ""}</span>
            </TabsTrigger>
            <TabsTrigger value="device">
              On this device <span className="tabular-nums">{d?.events.length ?? ""}</span>
            </TabsTrigger>
          </TabsList>
        </Tabs>
        <div className="flex-1" />
        {SOURCE === "sample" && <span className="self-center"><SampleTag /></span>}
      </PaneBar>
      <div className="mx-auto flex w-full max-w-5xl flex-col gap-4 p-6">
        {q.error && <p className="text-sm text-danger-text">Couldn't read the history: {String(q.error)}</p>}
        {q.isPending && (
          <div role="status" aria-label="Reading the history" className="flex flex-col gap-1">
            {[0, 1, 2].map((i) => <Skeleton key={i} variant="row" />)}
          </div>
        )}
        {d && !tab && (
          <>
            <p className="text-sm text-muted-foreground">
              Each override is one you typed in chat and allowed in the app. It's signed on the device it was made on, and the
              workspace's checks only count signed ones.
            </p>
            {d.overrides.length === 0 ? (
              <p className="rounded-lg border px-4 py-6 text-center text-sm text-muted-foreground">No overrides yet.</p>
            ) : (
              <ul className="flex flex-col divide-y rounded-lg border">
                {d.overrides.map((o) => (
                  <li key={o.id}>
                    <button
                      type="button"
                      onClick={() => set({ override: o.id })}
                      className="flex w-full items-start gap-3 px-4 py-3 text-left outline-none hover:bg-accent focus-visible:bg-accent"
                    >
                      <span className="mt-0.5 shrink-0 font-mono"><Badge variant="outline">{o.gate}</Badge></span>
                      <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                        <span className="type-body truncate">“{o.reason}”</span>
                        <span className="truncate text-xs text-muted-foreground">
                          {o.items.length > 0 ? o.items.map((i) => i.path).filter((p, n, a) => a.indexOf(p) === n).join(", ") : gateLabel(o.gate)}
                        </span>
                      </span>
                      <span className="flex shrink-0 flex-col items-end gap-0.5 text-xs">
                        <span className="text-muted-foreground">{o.at ? when(o.at) : ""}</span>
                        <Signed o={o} />
                      </span>
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </>
        )}
        {d && tab === "device" && <DeviceEvents events={d.events} when={when} />}
      </div>
    </Page>
  );
}

function Signed({ o }: { o: Override }) {
  return o.verified ? (
    <span className="flex items-center gap-1 text-success-text"><Icon name="verified" /> Signed</span>
  ) : (
    <span className="flex items-center gap-1 text-danger-text" title={o.verify_note}><Icon name="gpp_bad" /> Not verified</span>
  );
}

function OverrideSheet({ o, onClose }: { o?: Override; onClose: () => void }) {
  const when = useWhen();
  const url = o?.commit?.url;
  return (
    <DetailSheet
      open={!!o}
      onClose={onClose}
      kind="Gate override"
      title={o ? `${o.gate}: ${gateLabel(o.gate)}` : undefined}
      description={o?.at ? when(o.at) : undefined}
      badge={o && <Signed o={o} />}
    >
      {o && (
        <>
          <dl className="flex flex-col gap-4">
            <Fact label="Why, in your words">
              <blockquote className="border-l-2 pl-3">{o.reason}</blockquote>
              {o.reason_masked && <span className="text-xs text-muted-foreground">An employer reference is masked, so the record itself passes H25.</span>}
            </Fact>
            <Fact label="Who and where">{whoLine(o)}</Fact>
            <Fact label="Commit">
              {o.commit ? (
                url ? (
                  <a
                    href={url}
                    className="font-mono text-primary underline underline-offset-2 hover:no-underline"
                    onClick={(e) => {
                      if (!IN_APP) return;
                      e.preventDefault();
                      void openUrl(url).catch((err) => toast.error(String(err)));
                    }}
                  >
                    {o.commit.sha.slice(0, 12)}
                  </a>
                ) : (
                  <span className="font-mono">{o.commit.sha.slice(0, 12)}</span>
                )
              ) : (
                <span className="text-muted-foreground">Not committed yet</span>
              )}
              {o.commit?.subject && <span className="block text-sm text-muted-foreground">{o.commit.subject}</span>}
            </Fact>
            {!o.verified && (
              <Fact label="Signature">
                <span className="text-danger-text">{o.verify_note}. The checks don't count this line.</span>
              </Fact>
            )}
          </dl>
          {o.items.length > 0 && (
            <SheetSection title="What went in" count={o.items.length} defaultOpen>
              <MoreList
                items={o.items}
                render={(i) => (
                  <div className="flex items-baseline gap-2">
                    <span className="min-w-0 flex-1 break-all font-mono text-xs">{i.path}</span>
                    <span className="shrink-0 text-xs text-muted-foreground">
                      {i.rule} <span className="tabular-nums">+{i.count}</span>
                    </span>
                  </div>
                )}
              />
            </SheetSection>
          )}
        </>
      )}
    </DetailSheet>
  );
}

function DeviceEvents({ events, when }: { events: OverrideEvent[]; when: (iso: string) => string }) {
  if (events.length === 0) return <p className="rounded-lg border px-4 py-6 text-center text-sm text-muted-foreground">Nothing on this device yet.</p>;
  return (
    <>
      <p className="text-sm text-muted-foreground">Overrides used, refused or released at a push on this device. These stay here; they aren't synced.</p>
      <ul className="flex flex-col divide-y rounded-lg border">
        {events.map((e, n) => {
          const w = eventWords(e.result);
          return (
            <li key={n} className="flex items-start gap-3 px-4 py-3 text-sm">
              <span className={cn("mt-0.5", w.tone)}><Icon name={w.icon} /></span>
              <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                <span>{w.label}{e.gate ? ` · ${e.gate}` : ""}</span>
                {e.reason && <span className="truncate text-xs text-muted-foreground">{e.reason}</span>}
              </span>
              <span className="shrink-0 text-xs text-muted-foreground">{e.at ? when(e.at) : ""}</span>
            </li>
          );
        })}
      </ul>
    </>
  );
}
