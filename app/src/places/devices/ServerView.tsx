// Devices › Home server (SY-72; Figma "Synapse — Stage L designs", page 07 Devices and sync, frame
// 8:14965). The relay, phone alerts and app updates, running on the person's own server (D258).
// One ready update leads as the Needs You block, with the version kept for rollback in the same
// sentence; the apps the container updates follow, Warpcore first; each app with a kept or offered
// version has its own rows with Roll back and Check for updates (L5.12, LS18).
//
// An app run by its own service app (Warpcore's warpcore-server, X15e) is shown, never driven: its
// status comes from the service app through the relay, and its rows link to the product's own
// Settings → Updates, where its owner accepts, chooses automatic, and rolls back.
//
// The relay link sits on the right as a plain status (D270): linked automatically, which relay,
// when this device last verified it. Linking needs the person only when security requires it: a
// new home server reached from afar needs its link code, a relay that changed is never signed in
// to, and a device that isn't a member yet is paired from a trusted one. Only then does a field
// show, to paste the server's address and code.
//
// Unicron parts: PlaceHead, NeedsYou, SectionHeader, Table, Badge, FieldRow, FieldRowAction,
// TextField, Button, Banner.
import brand from "@brand/brand.json";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AppFrameColumn, AppFrameInset, Badge, Banner, Button, FieldRow, FieldRowAction, NeedsYou, SectionHeader, Table, TableBody, TableCell, TableHead, TableHeader,
  TableRow, TextField, toast,
} from "@unicron/ui";
import { useState } from "react";
import { api, openUrl } from "@/lib/engine";
import { PlaceHead } from "@/shared/PlaceHead";
import { DevicesViews } from "./DevicesListView";
import { RELAY } from "./SyncView";
import { appStateWord, readyUpdate, relayLine, relayNeedsYou, runByServiceApp, type RelayState, type ServerApp } from "./sync-words";

const open = (url: string) => void openUrl(url).catch((e) => toast.error(String(e)));

export function ServerView() {
  const qc = useQueryClient();
  const relay = useQuery({ queryKey: RELAY, queryFn: () => api<RelayState>("relay_state"), refetchInterval: 5_000 });
  const [later, setLater] = useState<string | null>(null);
  const [address, setAddress] = useState("");
  const [code, setCode] = useState("");
  const refresh = () => void qc.invalidateQueries({ queryKey: RELAY });
  const act = useMutation({
    mutationFn: ({ method, app }: { method: "server_check" | "server_update" | "server_rollback"; app: string }) => api<ServerApp>(method, { app }),
    onSuccess: (a, v) => {
      if (v.method === "server_update") toast.success(`${a.name} is updating. The old version is kept.`);
      if (v.method === "server_rollback") toast.success(`${a.name} is going back to ${a.previous ?? "the kept version"}.`);
      refresh();
    },
  });
  const link = useMutation({
    mutationFn: () => api<{ state: string }>("relay_choose", { kind: "home", url: address.trim() || undefined, code: code.trim() || undefined }),
    onSuccess: (r) => {
      if (r.state === "linked") toast.success("Linked.");
      refresh();
    },
  });
  const r = relay.data;
  const home = r?.kind === "home";
  const apps = r?.updates?.apps ?? [];
  const ready = readyUpdate(apps);
  const showReady = ready && later !== `${ready.app}@${ready.offered}`;
  const asks = !home || relayNeedsYou(r);
  const err = (relay.error ?? act.error ?? link.error) as Error | null;
  const busy = (method: string, app: string) => act.isPending && act.variables?.method === method && act.variables.app === app;

  return (
    <AppFrameColumn>
      <div className="flex flex-col pb-16">
        <PlaceHead
          overline="07 // Devices // Home server"
          title="Home server"
          waiting={!showReady}
          below={
            <>
              <p className="type-body text-text-secondary">The relay, phone notifications and app updates, running on your own server.</p>
              <DevicesViews />
            </>
          }
        />
        <AppFrameInset>
          {err && <div className="pb-6"><Banner tone="critical" title={err.message} /></div>}
          <div className="grid grid-cols-1 gap-8 lg:grid-cols-[1fr_340px]">
            <div className="flex min-w-0 flex-col gap-8">
              {home && showReady && (
                <NeedsYou look="card"
                  title="Needs you // 1 update ready"
                  body={
                    runByServiceApp(ready)
                      ? `${ready.name} ${ready.offered} is signed${ready.downloaded ? " and downloaded" : ""} on your server. ${ready.name}'s own Settings installs it.`
                      : `${ready.name} ${ready.offered} is signed and ready on your server.${ready.version ? ` ${ready.version} is kept so you can roll back.` : ""}`
                  }
                  action={
                    runByServiceApp(ready) ? (
                      ready.link ? <Button variant="default" onClick={() => open(ready.link!)}>{`Open ${ready.name}`}</Button> : undefined
                    ) : (
                      <Button variant="default" loading={busy("server_update", ready.app)} onClick={() => act.mutate({ method: "server_update", app: ready.app })}>Restart to update</Button>
                    )
                  }
                  secondaryAction={<Button variant="secondary" onClick={() => setLater(`${ready.app}@${ready.offered}`)}>Later</Button>}
                />
              )}
              {home && (
                <section aria-label="Apps it updates" className="flex flex-col">
                  <SectionHeader title="Apps it updates" count={apps.length} />
                  {apps.length === 0 ? (
                    <p className="type-body py-3 text-text-secondary">Updates are off on this server.</p>
                  ) : (
                    <Table label="Apps it updates">
                      <TableHeader>
                        <TableRow>
                          <TableHead>App</TableHead>
                          <TableHead>Running</TableHead>
                          <TableHead>Latest</TableHead>
                          <TableHead>State</TableHead>
                        </TableRow>
                      </TableHeader>
                      <TableBody>
                        {apps.map((a) => (
                          <TableRow key={a.app}>
                            <TableCell>{a.name}</TableCell>
                            <TableCell>{a.version ?? "None"}</TableCell>
                            <TableCell>{a.offered ?? a.version ?? "—"}</TableCell>
                            <TableCell>
                              <Badge tone={a.state === "available" ? "warning" : a.state === "up_to_date" || a.state === "updated" ? "live" : a.state === "failed" ? "critical" : null}>
                                {appStateWord(a)}
                              </Badge>
                            </TableCell>
                          </TableRow>
                        ))}
                      </TableBody>
                    </Table>
                  )}
                </section>
              )}
              {home &&
                apps.filter((a) => a.state !== "not_installed" && a.state !== "off").map((a) => (
                  <section key={a.app} aria-label={a.name} className="flex flex-col">
                    <SectionHeader
                      title={a.name}
                      action={
                        runByServiceApp(a) ? (
                          a.link ? <Button variant="ghost" onClick={() => open(a.link!)}>{`Open ${a.name}'s Settings`}</Button> : undefined
                        ) : (
                          <Button variant="ghost" loading={busy("server_check", a.app)} onClick={() => act.mutate({ method: "server_check", app: a.app })}>Check for updates</Button>
                        )
                      }
                    />
                    {runByServiceApp(a) && <p className="type-caption pb-2 text-text-secondary">{`Updated by ${a.name}'s own service app. Accept, choose automatic, or roll back in ${a.name}'s Settings → Updates.`}</p>}
                    {a.offered && <FieldRow label="Ready">{`${a.offered} · signed${a.downloaded ? " · downloaded" : ""}`}</FieldRow>}
                    <FieldRow label="Running">{a.version ?? "None"}</FieldRow>
                    {a.previous && runByServiceApp(a) && <FieldRow label="Kept for rollback">{a.previous}</FieldRow>}
                    {a.previous && !runByServiceApp(a) && (
                      <FieldRow
                        label="Kept for rollback"
                        action={<FieldRowAction loading={busy("server_rollback", a.app)} onClick={() => act.mutate({ method: "server_rollback", app: a.app })}>{`Roll back to ${a.previous}`}</FieldRowAction>}
                      >
                        {a.previous}
                      </FieldRow>
                    )}
                    {a.error && <p className="type-caption pt-2 text-critical-text">{a.error}</p>}
                  </section>
                ))}
              {!home && (
                <section aria-label="Link your server" className="flex flex-col gap-3">
                  <SectionHeader title="Link your server" />
                  <p className="type-body text-text-body">{`Run the ${brand.name} container on your server. On the same network, this Mac finds it and links by itself.`}</p>
                </section>
              )}
            </div>

            <section aria-label="Relay" className="flex flex-col gap-4">
              <SectionHeader title="Relay" />
              {r && r.state === "linked" && r.url ? (
                <FieldRow size="stacked" label={home ? "Linked automatically" : "Hosted by Synapse"}>{r.url.replace(/^https?:\/\//, "")}</FieldRow>
              ) : null}
              {r && <p className="type-caption text-text-secondary">{relayLine(r)}</p>}
              {asks && (
                <form
                  className="flex flex-col gap-3"
                  onSubmit={(e) => {
                    e.preventDefault();
                    link.mutate();
                  }}
                >
                  <TextField label="Server address" value={address} onChange={(e) => setAddress(e.target.value)} placeholder="https://relay.example.com" />
                  {(r?.state === "needs-code" || code) && (
                    <TextField label="Link code" value={code} onChange={(e) => setCode(e.target.value)} placeholder="From the server's log" />
                  )}
                  <div><Button type="submit" variant="secondary" loading={link.isPending}>{home ? "Try again" : "Find my server"}</Button></div>
                </form>
              )}
            </section>
          </div>
        </AppFrameInset>
      </div>
    </AppFrameColumn>
  );
}
