// Devices (SY-70; Figma "Synapse — Stage L designs", page 07 Devices and sync, frame 8:12719).
// Every paired device with its last sync, its key in words and a state word; the fleet key in one
// line; choosing a device opens its details beside the list, with removal explained before its
// button (item L5.18). The engine is sy-hub's `roster` and `removal`, through the service's
// `devices` and `device_remove`. Removal is undone only by pairing again.
//
// L5.19: the Devices place's views (the list, sync, the home server) sit under the head; a phone's
// last sync is when this desktop last sent it its view; and a sign-in request from the fallback
// sign-in page (L5.16) waits here as the Needs You block, answered with `pair_answer`, which then
// runs as a pairing does (the words on SY-73).
//
// Unicron parts: PlaceHead, SectionHeader, ListRow in a list card, IconTile, StatusOrb, Badge,
// FieldRow, Button, ConfirmDialog, Banner (canvas v66).
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import {
  AppFrameColumn, AppFrameInset, Badge, Banner, Button, ConfirmDialog, FieldRow, IconTile, ListRow, NeedsYou, SectionHeader, StatusOrb, toast,
} from "@unicron/ui";
import { useState } from "react";
import type { DeviceRemoved } from "@/generated/DeviceRemoved";
import type { KitStatus } from "@/generated/KitStatus";
import type { PairState } from "@/generated/PairState";
import { api } from "@/lib/engine";
import { ViewsRow } from "@/shared/list-detail";
import { PlaceHead } from "@/shared/PlaceHead";
import { STATE_WORD, canWords, deviceRows, fingerprint, pairedWords, type DevicesAnswer } from "./device-rows";
import { serverRow, type RelayState } from "./sync-words";

const VIEWS = [
  { id: "list", label: "Devices" },
  { id: "sync", label: "Sync" },
  { id: "server", label: "Home server" },
] as const;

/** The Devices place's views, under each head. Pairing and the recovery kit open from the list. */
export function DevicesViews() {
  return <ViewsRow label="Devices' views" param="view" views={VIEWS} />;
}

const DEVICES = ["devices"] as const;

export function DevicesListView() {
  const qc = useQueryClient();
  const navigate = useNavigate({ from: "/devices" });
  const devices = useQuery({ queryKey: DEVICES, queryFn: () => api<DevicesAnswer>("devices"), refetchInterval: 10_000 });
  const kit = useQuery({ queryKey: ["recovery_state"], queryFn: () => api<KitStatus>("recovery_state") });
  const relay = useQuery({ queryKey: ["relay_state"], queryFn: () => api<RelayState>("relay_state"), refetchInterval: 10_000 });
  // This device's name as its system gives it, and which system: "Voyager-2 · this Mac".
  const profile = useQuery({ queryKey: ["profile"], queryFn: () => api<{ device: string; system: string }>("profile") });
  const request = relay.data?.signin[0];
  const server = relay.data ? serverRow(relay.data) : null;
  const answer = useMutation({
    mutationFn: (link: string) => api<PairState>("pair_answer", { link }),
    onSuccess: (s) => {
      qc.setQueryData(["pair_state"], s);
      void navigate({ search: { view: "pair" } });
    },
  });
  const [chosen, setChosen] = useState<string | null>(null);
  const [asking, setAsking] = useState(false);

  // Until the profile answers, the system from the browser's own words, so the row never reads "this computer" on a Mac first.
  const ua = typeof navigator === "undefined" ? "" : navigator.userAgent;
  const here = { device: profile.data?.device, system: profile.data?.system ?? (/Mac/.test(ua) ? "macos" : /Windows/.test(ua) ? "windows" : null) };
  const rows = devices.data ? deviceRows(devices.data, undefined, here) : [];
  // Canvas v66: details open only for a device you choose.
  const picked = rows.find((r) => r.device === chosen) ?? null;
  const thisName = rows.find((r) => r.this)?.deviceName ?? "this desktop";

  const remove = useMutation({
    mutationFn: (device: string) => api<DeviceRemoved>("device_remove", { device }),
    onSuccess: (r) => {
      setAsking(false);
      setChosen(null);
      toast.success(`${r.name ?? "The device"} was removed. Its key no longer works.`);
      if (r.fleet === "new-kit-needed") toast.warning("It held your recovery kit. Make a new kit.");
      void qc.invalidateQueries({ queryKey: DEVICES });
      void qc.invalidateQueries({ queryKey: ["recovery_state"] });
    },
  });
  const err = (devices.error ?? remove.error ?? answer.error) as Error | null;
  const k = kit.data;
  const fleetLine = !k?.made
    ? "No recovery kit yet."
    : k.here
      ? `On ${thisName}. Backups in your recovery kit.`
      : "On another desktop. Backups in your recovery kit.";

  const asleep = rows.filter((r) => r.state === "asleep").length;
  const fact = devices.data ? [`${rows.length} device${rows.length === 1 ? "" : "s"}`, asleep ? `${asleep} asleep` : null].filter(Boolean).join(" · ") : undefined;

  return (
    <AppFrameColumn>
      {/* The head keeps its own 28 under the views row: no stack gap on top of it (design: 32). */}
      <div className="flex flex-col pb-16">
        <PlaceHead
          title="Devices"
          waiting={!request}
          actions={
            <div className="flex items-center gap-3">
              {fact && <span className="type-caption text-text-label">{fact}</span>}
              <Button variant="secondary" onClick={() => void navigate({ search: { view: "pair" } })}>Pair a device</Button>
            </div>
          }
          below={<DevicesViews />}
        />
        <AppFrameInset>
          {err && <div className="pb-6"><Banner tone="critical" title={err.message} /></div>}
          {request && (
            <div className="pb-8">
              <NeedsYou look="card"
                title={`Needs you · ${relay.data!.signin.length} sign-in request${relay.data!.signin.length === 1 ? "" : "s"}`}
                body={`${request.name} asks to join this workspace${request.via === "sso" ? `, signed in as ${request.who}` : `, through ${request.who}`}. You check four words next.`}
                action={<Button variant="default" loading={answer.isPending} onClick={() => answer.mutate(request.link)}>Check the words</Button>}
              />
            </div>
          )}
          {/* Canvas v66: one list card of devices, then how they sync. A chosen device opens its
              details beside the list (360 wide); with none chosen the list stands alone. */}
          <div className={picked ? "grid grid-cols-1 gap-8 lg:grid-cols-[1fr_360px]" : "grid grid-cols-1 gap-8"}>
            <div className="flex min-w-0 flex-col gap-8">
              <section aria-labelledby="devices-paired" className="flex flex-col gap-2">
                <SectionHeader id="devices-paired" title="Paired devices" count={rows.length} />
                <ul className="rule-box flex flex-col rounded-xl bg-surface-raised py-1">
                  {rows.map((r) => (
                    <ListRow
                      key={r.device}
                      render={<li />}
                      leading={<IconTile size="s" icon={r.scope === "phone" ? "mobile" : "laptop"} />}
                      title={r.deviceName}
                      meta={r.keyWords}
                      badge={r.this ? <Badge>This device</Badge> : undefined}
                      status={
                        <span className="flex items-center gap-1.5">
                          <StatusOrb size="xs" tooltip={false} state={r.state === "synced" ? "done" : r.state === "asleep" ? "paused" : "idle"} />
                          {r.state === "synced" ? `Synced ${r.lastSync}` : r.state === "asleep" ? `Asleep · seen ${r.lastSync}` : STATE_WORD.new}
                        </span>
                      }
                      selected={picked?.device === r.device}
                      onClick={() => setChosen(picked?.device === r.device ? null : r.device)}
                    />
                  ))}
                </ul>
              </section>
              <section aria-labelledby="devices-sync" className="flex flex-col gap-2">
                <SectionHeader id="devices-sync" title="How they sync" />
                <ul className="rule-box flex flex-col rounded-xl bg-surface-raised py-1">
                  {server && (
                    <ListRow
                      render={<li />}
                      leading={<IconTile size="s" icon="data--base" />}
                      title={server.name}
                      meta={`Relay · reached ${server.reached}`}
                      status={
                        <span className="flex items-center gap-1.5">
                          <StatusOrb size="xs" tooltip={false} state={server.live ? "done" : "needs-you"} />
                          {server.state}
                        </span>
                      }
                      onClick={() => void navigate({ search: { view: "server" } })}
                    />
                  )}
                  <ListRow
                    render={<li />}
                    leading={<IconTile size="s" icon="cloud" />}
                    title="Sync and transport"
                    meta="Same network first, then the relay"
                    onClick={() => void navigate({ search: { view: "sync" } })}
                  />
                  <ListRow
                    render={<li />}
                    leading={<IconTile size="s" icon="password" />}
                    title="Fleet key"
                    meta={fleetLine}
                    status={k && !k.made ? "Make a kit" : undefined}
                    onClick={() => void navigate({ search: { view: "recovery" } })}
                  />
                </ul>
              </section>
            </div>

            {picked && (
              <section aria-label={picked.name} className="flex flex-col gap-4">
                <SectionHeader title={picked.name} />
                <div className="flex flex-col">
                  <FieldRow size="stacked" label="Kind">{picked.scope === "phone" ? "Phone" : "Desktop"}</FieldRow>
                  <FieldRow size="stacked" label="Paired">{pairedWords(picked)}</FieldRow>
                  <FieldRow size="stacked" label="Key">{`${picked.scope === "phone" ? "Phone key" : "Device key"} ${fingerprint(picked.key)} · ${picked.scope === "phone" ? "limited" : "full access"}`}</FieldRow>
                  <FieldRow size="stacked" label="Can">{canWords(picked.scope)}</FieldRow>
                </div>
                {!picked.this && (
                  <>
                    <SectionHeader title="Remove this device" />
                    <p className="type-body text-text-body">Its key stops working on every other device at once. It loses live state, claims and approvals. Files already on it stay. You can pair it again later.</p>
                    <div className="flex">
                      <ConfirmDialog
                        open={asking}
                        onOpenChange={setAsking}
                        trigger={<Button variant="destructive">{`Remove ${picked.name}`}</Button>}
                        title={`Remove ${picked.name}?`}
                        description="Its key stops working everywhere. To use it again, pair it again."
                        confirmLabel="Remove"
                        tone="destructive"
                        onConfirm={() => remove.mutateAsync(picked.device)}
                        error={remove.error ? (remove.error as Error).message : undefined}
                      />
                    </div>
                  </>
                )}
              </section>
            )}
          </div>
        </AppFrameInset>
      </div>
    </AppFrameColumn>
  );
}
