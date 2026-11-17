// Devices › Sync and transport (SY-71; Figma "Synapse — Stage L designs", page 07 Devices and sync,
// frame 8:12926). Three questions, in the order people ask them: how do my devices reach each other
// (the routes, tried in order, each with a state word), where does the relay run (hosted by Synapse,
// or your own server), and whether the relay keeps git bundles. What the relay can see is stated
// from its own `/v1/about` (LS19). Nothing here needs a port or an address; that is SY-72's.
//
// The engine is the hub's transport (`transport_status`, L5.9) and the relay link
// (`relay_state`, `relay_choose`, `relay_bundles`, L5.11), wired into the service by L5.19.
//
// Unicron parts: PlaceHead, SectionHeader, ListRow, Tile (the Candidate Card's parts, as the Sources
// overlaps draw it: G12 isn't in Unicron's code library yet), Badge, Button, ToggleRow, Banner.
import brand from "@brand/brand.json";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { AppFrameColumn, AppFrameInset, Badge, Banner, Button, ListRow, SectionHeader, Tile, ToggleRow, toast } from "@unicron/ui";
import type { TransportStatus } from "@/generated/TransportStatus";
import { api } from "@/lib/engine";
import { PlaceHead } from "@/shared/PlaceHead";
import { DevicesViews } from "./DevicesListView";
import { ROUTES, relayLine, relayMeta, routeState, usageWords, type RelayState } from "./sync-words";

export const RELAY = ["relay_state"] as const;

export function SyncView() {
  const qc = useQueryClient();
  const navigate = useNavigate({ from: "/devices" });
  const relay = useQuery({ queryKey: RELAY, queryFn: () => api<RelayState>("relay_state"), refetchInterval: 10_000 });
  const transport = useQuery({ queryKey: ["transport_status"], queryFn: () => api<TransportStatus>("transport_status"), refetchInterval: 10_000 });
  const choose = useMutation({
    mutationFn: (kind: "hosted" | "home") => api<{ state: string }>("relay_choose", { kind }),
    onSuccess: (r) => {
      if (r.state === "linked") toast.success("Linked.");
      void qc.invalidateQueries({ queryKey: RELAY });
      void qc.invalidateQueries({ queryKey: ["transport_status"] });
      if (r.state !== "linked") void navigate({ search: { view: "server" } });
    },
  });
  const bundles = useMutation({
    mutationFn: (on: boolean) => api("relay_bundles", { on }),
    onSuccess: () => void qc.invalidateQueries({ queryKey: RELAY }),
  });
  const r = relay.data;
  const t = transport.data;
  const linked = r?.state === "linked";
  const count = ROUTES.filter((x) => routeState(x.route, t) !== "Off").length;
  const err = (relay.error ?? transport.error ?? choose.error ?? bundles.error) as Error | null;
  const bundlesOn = r?.usage?.bundles_on ?? false;

  return (
    <AppFrameColumn>
      <div className="flex flex-col gap-8 pb-16">
        <PlaceHead
          overline="07 // Devices // Sync"
          title="Sync and transport"
          below={
            <>
              <p className="type-body text-text-secondary">How your devices connect, and where the relay runs.</p>
              <DevicesViews />
            </>
          }
        />
        <AppFrameInset>
          {err && <div className="pb-6"><Banner tone="critical" title={err.message} /></div>}
          <div className="grid grid-cols-1 gap-8 lg:grid-cols-[1fr_380px]">
            <div className="flex min-w-0 flex-col gap-8">
              <section aria-label="How devices connect" className="flex flex-col">
                <SectionHeader title="How devices connect, tried in order" count={count} />
                <ol className="flex flex-col">
                  {ROUTES.map((x, i) => {
                    const state = routeState(x.route, t);
                    return (
                      <ListRow
                        key={x.route}
                        render={<li />}
                        index={String(i + 1).padStart(2, "0")}
                        title={x.title}
                        meta={x.route === "relay" ? relayMeta(t?.relay ?? r?.kind ?? null) : x.meta}
                        metaStyle="label"
                        status={state}
                      />
                    );
                  })}
                </ol>
              </section>

              <section aria-label="Where the relay runs" className="flex flex-col gap-4">
                <SectionHeader title="Where the relay runs" />
                <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
                  <Tile edge={r?.kind === "hosted" ? "primary" : "none"} selected={r?.kind === "hosted"}>
                    <div className="flex h-full flex-col gap-3 p-4">
                      <span className="flex items-start gap-3">
                        <span className="type-display-sm" aria-hidden>01</span>
                        <span className="flex flex-1 flex-col gap-0.5">
                          <span className="type-ui">{`Hosted by ${brand.name}`}</span>
                          <span className="type-meta text-text-secondary">Paid · no setup</span>
                        </span>
                        {r?.kind === "hosted" && <Badge tone="live">In use</Badge>}
                      </span>
                      <ul className="type-caption flex flex-col gap-1">
                        <li>{`Run by ${brand.name}`}</li>
                        <li>End-to-end encrypted</li>
                      </ul>
                      {r?.kind !== "hosted" && (
                        <span>
                          <Button variant="outline" disabled={!r?.hosted_url} loading={choose.isPending && choose.variables === "hosted"} onClick={() => choose.mutate("hosted")}>
                            Switch to hosted
                          </Button>
                        </span>
                      )}
                    </div>
                  </Tile>
                  <Tile edge={r?.kind === "home" ? "primary" : "none"} selected={r?.kind === "home"}>
                    <div className="flex h-full flex-col gap-3 p-4">
                      <span className="flex items-start gap-3">
                        <span className="type-display-sm" aria-hidden>02</span>
                        <span className="flex flex-1 flex-col gap-0.5">
                          <span className="type-ui">Your home server</span>
                          <span className="type-meta text-text-secondary">{r?.kind === "home" && r.url ? r.url.replace(/^https?:\/\//, "") : "One container · Unraid, TrueNAS or compose"}</span>
                        </span>
                        <Badge tone="needs-you">Recommended</Badge>
                      </span>
                      <ul className="type-caption flex flex-col gap-1">
                        <li>You keep full control of content</li>
                        <li>The same container updates your server apps</li>
                        {r?.kind === "home" && r.linked_at ? <li>{`In use since ${new Date(r.linked_at * 1000).toISOString().slice(0, 10)}`}</li> : null}
                      </ul>
                      <span>
                        {r?.kind === "home" ? (
                          <Button onClick={() => void navigate({ search: { view: "server" } })}>Manage server</Button>
                        ) : (
                          <Button loading={choose.isPending && choose.variables === "home"} onClick={() => choose.mutate("home")}>Use my server</Button>
                        )}
                      </span>
                    </div>
                  </Tile>
                </div>
                {r && r.state !== "none" && <p className="type-caption text-text-secondary">{relayLine(r)}</p>}
              </section>
            </div>

            <div className="flex flex-col gap-8">
              <section aria-label="Git bundle store" className="flex flex-col gap-3">
                <SectionHeader title="Git bundle store" />
                <ToggleRow
                  label="Keep encrypted git bundles on the relay"
                  description={bundlesOn ? "On: devices that are never online together still sync." : "Off: devices sync while both are online, or through your git remote."}
                  checked={bundlesOn}
                  disabled={!linked || r?.about?.bundles === false}
                  onCheckedChange={(next: boolean) => bundles.mutate(next)}
                />
                <p className="type-caption text-text-secondary">Turn this on if your devices are rarely online at the same time and you have no git remote.</p>
              </section>
              {r?.about && (
                <section aria-label="What the relay sees" className="flex flex-col gap-3">
                  <SectionHeader title="What the relay sees" />
                  <ul className="type-caption flex flex-col gap-1 text-text-body">
                    {r.about.sees.map((s) => <li key={s}>{s}</li>)}
                  </ul>
                  <SectionHeader title="Never sent in the clear" />
                  <ul className="type-caption flex flex-col gap-1 text-text-body">
                    {r.about.never_sees.map((s) => <li key={s}>{s}</li>)}
                  </ul>
                  {r.usage && <p className="type-caption text-text-secondary">{`Held for this workspace: ${usageWords(r.usage)}.`}</p>}
                </section>
              )}
            </div>
          </div>
        </AppFrameInset>
      </div>
    </AppFrameColumn>
  );
}
