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
// Unicron parts: PlaceHead, SectionHeader, Table (selectable), Badge, FieldRow, Button,
// ConfirmDialog, Banner.
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import {
  AppFrameColumn, AppFrameInset, Badge, Banner, Button, ConfirmDialog, FieldRow, NeedsYou, SectionHeader,
  Table, TableBody, TableCell, TableHead, TableHeader, TableRow, toast,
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
  const picked = rows.find((r) => r.device === chosen) ?? rows.find((r) => !r.this) ?? null;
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

  return (
    <AppFrameColumn>
      {/* The head keeps its own 28 under the views row: no stack gap on top of it (design: 32). */}
      <div className="flex flex-col pb-16">
        <PlaceHead
          overline="07 // Devices"
          title="Devices"
          waiting={!request}
          actions={<Button onClick={() => void navigate({ search: { view: "pair" } })}>Pair a device</Button>}
          below={
            <>
              <p className="type-body text-text-secondary">Every device that can reach this workspace, when it last synced, and what its key lets it do.</p>
              <DevicesViews />
            </>
          }
        />
        <AppFrameInset>
          {err && <div className="pb-6"><Banner tone="critical" title={err.message} /></div>}
          {request && (
            <div className="pb-8">
              <NeedsYou look="card"
                title={`Needs you // ${relay.data!.signin.length} sign-in request${relay.data!.signin.length === 1 ? "" : "s"}`}
                body={`${request.name} asks to join this workspace${request.via === "sso" ? `, signed in as ${request.who}` : `, through ${request.who}`}. You check four words next.`}
                action={<Button variant="default" loading={answer.isPending} onClick={() => answer.mutate(request.link)}>Check the words</Button>}
              />
            </div>
          )}
          {/* The design's two columns, 736 and 360 with 32 between, across the whole main width.
              With no device to detail, the list takes the whole width, not a column beside an empty one. */}
          <div className={picked ? "grid grid-cols-1 gap-8 lg:grid-cols-[1fr_360px]" : "grid grid-cols-1 gap-8"}>
            <div className="flex min-w-0 flex-col gap-8">
              <section aria-label="Paired devices" className="flex flex-col">
                <SectionHeader title="Paired devices" count={rows.length} />
                <Table label="Paired devices" selectable>
                  <TableHeader>
                    <TableRow>
                      <TableHead>Device</TableHead>
                      <TableHead>Last sync</TableHead>
                      <TableHead>Key</TableHead>
                      <TableHead>State</TableHead>
                    </TableRow>
                  </TableHeader>
                  <TableBody>
                    {rows.map((r) => (
                      <TableRow key={r.device} selected={picked?.device === r.device} onClick={() => setChosen(r.device)}>
                        <TableCell>{r.name}</TableCell>
                        <TableCell>{r.lastSync}</TableCell>
                        <TableCell>{r.keyWords}</TableCell>
                        <TableCell><Badge tone={r.state === "synced" ? "live" : null}>{STATE_WORD[r.state]}</Badge></TableCell>
                      </TableRow>
                    ))}
                  </TableBody>
                </Table>
              </section>
              {server && (
                <section aria-label="Home server" className="flex flex-col">
                  <SectionHeader title="Home server" />
                  <Table label="Home server" selectable>
                    <TableHeader>
                      <TableRow>
                        <TableHead>Server</TableHead>
                        <TableHead>Last reached</TableHead>
                        <TableHead>Role</TableHead>
                        <TableHead>State</TableHead>
                      </TableRow>
                    </TableHeader>
                    <TableBody>
                      <TableRow onClick={() => void navigate({ search: { view: "server" } })}>
                        <TableCell>{server.name}</TableCell>
                        <TableCell>{server.reached}</TableCell>
                        <TableCell>Relay</TableCell>
                        <TableCell><Badge tone={server.live ? "live" : null}>{server.state}</Badge></TableCell>
                      </TableRow>
                    </TableBody>
                  </Table>
                </section>
              )}
              <section aria-label="Fleet key" className="flex flex-col gap-3">
                <SectionHeader title="Fleet key" />
                <p className="type-body text-text-body">{fleetLine}</p>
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
