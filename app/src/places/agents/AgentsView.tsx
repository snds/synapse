// Agents (drawn: Mobile / 13 `42:2021`, Desktop / 09 `43:3393`; the brief's Y-28). The agent apps
// found on this device and the hosted surfaces to check, beside the one chosen (pushed on a phone
// and at medium width): what it reads, how it is found, the app's own entries in it, and connecting
// it with every change shown first. The drawn live connections and "last call" have no data in
// the engine (app spec gap 10), so the rows say what is true: found or not, connected or not.
import brand from "@brand/brand.json";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link, useNavigate, useSearch } from "@tanstack/react-router";
import { AppFrameInset, Badge, Banner, Button, FieldRow, FieldRowAction, ListRow, SectionHeader, toast, useAppFrame } from "@unicron/ui";
import { useState } from "react";
import { Connect, ENTRY_STATE, EntriesPanel, agentEntriesQuery, entryDoes, placeSize } from "@/components/AgentAppsView";
import type { AgentApp } from "@/generated/AgentApp";
import { api } from "@/lib/engine";
import { mixed, ordered, stateWords, summary, type Hosted, type HostedItem } from "@/lib/hosted";
import { classLabel } from "@/lib/workspace-class";
import { count3 } from "@/places/checks/model";
import { DetailColumn, ListDetail, NothingChosen, useBlockInHead } from "@/shared/list-detail";
import { ListRead } from "@/shared/list-states";
import { PlaceHead } from "@/shared/PlaceHead";
import { LoadsSection } from "./LoadsSection";

type Records = Record<string, { records: { path: string }[]; reach: { path: string; state: string }[] }>;

const versionOf = (a: AgentApp) => a.detect.find((d) => d.version)?.version ?? undefined;
const placesMeta = (a: AgentApp) => `${count3(a.locations.filter((l) => l.exists).length)} of ${count3(a.locations.length)} places${versionOf(a) ? ` · ${versionOf(a)}` : ""}`;

export function AgentsView() {
  const { app } = useSearch({ from: "/agents" });
  const navigate = useNavigate({ from: "/agents" });
  const frame = useAppFrame();
  const [endpoints, setEndpoints] = useState(false);
  const apps = useQuery({ queryKey: ["agent_apps", endpoints], queryFn: () => api<AgentApp[]>("agent_apps", { endpoints }), staleTime: 60_000 });
  const hosted = useQuery({ queryKey: ["hosted_surfaces"], queryFn: () => api<Hosted>("hosted_surfaces"), staleTime: 60_000 });
  const entries = useQuery(agentEntriesQuery);
  const list = apps.data ?? [];
  const found = list.filter((a) => a.detected);
  const missing = list.filter((a) => !a.detected);
  const items = hosted.data ? ordered(hosted.data.items) : [];
  const chosenApp = list.find((a) => a.id === app);
  const chosenHosted = items.find((i) => i.key === app);
  const pick = (id: string) => void navigate({ search: (prev) => ({ ...prev, app: id }), replace: frame.split });
  const blockHere = useBlockInHead();
  const row = (a: AgentApp) => (
    <ListRow
      key={a.id}
      render={<li />}
      title={a.label}
      meta={placesMeta(a)}
      metaStyle="label"
      status={a.detected ? "Found" : "Not found"}
      selected={frame.split && chosenApp?.id === a.id}
      onClick={() => pick(a.id)}
    />
  );

  const listPart = (
    <>
      <PlaceHead
        overline={apps.data ? `Agents · ${count3(found.length)} found` : "Agents"}
        title="Agents"
        count={apps.data ? list.length : undefined}
        actions={<Button variant="secondary" disabled={endpoints || apps.isFetching} onClick={() => setEndpoints(true)}>Check local model ports</Button>}
        waiting={blockHere}
      />
      <ListRead
        name="Agents"
        loadingLabel="Looking for agent apps"
        read={apps}
        empty={list.length === 0}
        emptyWords={{ title: "No agent apps found.", body: `None of the apps ${brand.name} knows is on this device.` }}
        failedTitle="Couldn't look for agent apps"
      >
        <section aria-labelledby="agents-found" className="flex flex-col pb-6">
          <SectionHeader id="agents-found" title="Found here" count={found.length} inset />
          <ul aria-label="Apps found here" className="flex flex-col">{found.map(row)}</ul>
        </section>
        {missing.length > 0 && (
          <section aria-labelledby="agents-missing" className="flex flex-col pb-6">
            <SectionHeader id="agents-missing" title="Not found here" count={missing.length} inset />
            <ul aria-label="Apps not found here" className="flex flex-col">{missing.map(row)}</ul>
          </section>
        )}
        {hosted.data && (
          <section aria-labelledby="agents-hosted" className="flex flex-col pb-6">
            <SectionHeader id="agents-hosted" title="Hosted" count={items.length} inset />
            <AppFrameInset>
              <p className="pb-3 type-caption text-text-secondary">
                Connectors and cloud agents' environments sign in on the vendor's servers. Check each by hand; it comes due again 30 days later. {summary(items)}
                {hosted.data.environments === 0 && <> To check a cloud environment too, list it with its repos in <span className="font-mono break-all">{hosted.data.file}</span>.</>}
              </p>
            </AppFrameInset>
            <ul aria-label="Hosted surfaces to check" className="flex flex-col">
              {items.map((i) => (
                <ListRow
                  key={i.key}
                  render={<li />}
                  title={i.title}
                  meta={[i.checked ? `Checked ${i.checked}` : "Not checked yet", `due ${i.due}`].join(" · ")}
                  metaStyle="label"
                  status={stateWords(i)}
                  selected={frame.split && chosenHosted?.key === i.key}
                  onClick={() => pick(i.key)}
                />
              ))}
            </ul>
          </section>
        )}
        {/* One link row: the tools kept in every agent app. The switch is in Settings. */}
        <AppFrameInset>
          <div className="pb-8">
            <FieldRow label="Tools in every app" action={<FieldRowAction render={<Link to="/settings" search={{ section: "costs" }} />}>Change</FieldRowAction>}>
              {entries.data ? (entries.data.keep ? "On" : "Off") : "—"}
            </FieldRow>
          </div>
        </AppFrameInset>
      </ListRead>
    </>
  );

  const detail = chosenApp ? <AppDetail key={chosenApp.id} app={chosenApp} />
    : chosenHosted ? <HostedDetail key={chosenHosted.key} item={chosenHosted} />
    : <AppFrameInset><NothingChosen section="Agents" thing="an agent app" /></AppFrameInset>;

  return (
    <ListDetail
      label="Agents"
      thing="an agent app"
      list={listPart}
      detail={detail}
      open={!!(chosenApp || chosenHosted)}
      onBack={() => void navigate({ search: (prev) => ({ ...prev, app: undefined }) })}
    />
  );
}

/** One agent app: what it reads, how it is found, the entries placed in it, and its connection. */
function AppDetail({ app }: { app: AgentApp }) {
  const records = useQuery({ queryKey: ["surface_records", app.id], queryFn: () => api<Records>("surface_records", { surface: app.id }) });
  const entries = useQuery(agentEntriesQuery);
  const connected = (records.data?.[app.id]?.records.length ?? 0) > 0;
  const over = app.locations.filter((l) => l.over_limit).length;
  const placed = (entries.data?.files ?? []).filter((f) => f.apps.includes(app.id)).flatMap((f) => f.entries.map((e) => ({ ...e, path: f.path })));
  return (
    <DetailColumn
      overline={["Agent app", app.detected ? "found" : "not found", versionOf(app), connected && "connected"].filter(Boolean).join(" · ")}
      title={app.label}
      link={{ to: "/agents", search: { app: app.id } }}
    >
      <div className="flex flex-col gap-8">
        {over > 0 && (
          <Banner tone="warning" size="compact" title={`${count3(over)} ${over === 1 ? "place is" : "places are"} over the app's size limit`} body="It may not read all of it." />
        )}
        <section aria-labelledby="agent-reads" className="flex flex-col">
          <SectionHeader id="agent-reads" title="What it reads" count={app.locations.length} />
          <ul className="flex flex-col">
            {app.locations.map((l) => (
              <ListRow
                key={l.path}
                render={<li />}
                title={<span className="font-mono break-all">{l.path}</span>}
                meta={[l.level, l.accepts.join(", ") || "settings", placeSize(l)].join(" · ")}
                metaStyle="label"
                status={l.exists ? undefined : "Missing"}
                badge={l.over_limit ? <Badge tone="warning">Over its limit</Badge> : undefined}
              />
            ))}
          </ul>
        </section>
        <LoadsSection app={app} />
        <section aria-labelledby="agent-found" className="flex flex-col">
          <SectionHeader id="agent-found" title="How it's found" count={app.detect.length} />
          <ul className="flex flex-col">
            {app.detect.map((d, i) => (
              <ListRow
                key={i}
                render={<li />}
                title={<span className="font-mono break-all">{d.value}</span>}
                meta={[d.kind, d.version, d.hosts.length ? d.hosts.join(", ") : undefined].filter(Boolean).join(" · ")}
                metaStyle="label"
                status={d.found ? "Found" : d.found === null ? "Not tried" : "Not found"}
              />
            ))}
          </ul>
        </section>
        <section aria-labelledby="agent-entries" className="flex flex-col">
          <SectionHeader id="agent-entries" title={`${brand.name}'s entries here`} count={placed.length} />
          {placed.length === 0 ? (
            <p className="type-caption text-text-secondary">None in {app.label}'s config yet. Turn on Tools in every app in Settings › Agent tools and costs.</p>
          ) : (
            <ul className="flex flex-col">
              {placed.map((e) => (
                <ListRow key={e.path + e.name} render={<li />} title={e.name} meta={entryDoes(e.name)} metaStyle="plain" status={ENTRY_STATE[e.state]} />
              ))}
            </ul>
          )}
        </section>
        <section aria-labelledby="agent-connect" className="flex flex-col gap-4">
          <SectionHeader id="agent-connect" title="Connection" />
          <Connect app={app} />
        </section>
      </div>
    </DetailColumn>
  );
}

/** A hosted surface: a checklist, since it signs in on the vendor's servers, out of this app's reach. */
function HostedDetail({ item }: { item: HostedItem }) {
  const queries = useQueryClient();
  const frame = useAppFrame();
  const size = frame.phone ? "stacked" : "default";
  const check = useMutation({
    mutationFn: ({ state }: { state?: "on" | "off" }) => api<{ key: string; date: string }>("hosted_check", { key: item.key, state }),
    onSuccess: () => {
      void queries.invalidateQueries({ queryKey: ["hosted_surfaces"] });
      toast.success(`${item.title} checked`);
    },
    onError: (e) => toast.error(`Not recorded: ${String(e)}`),
  });
  const connector = item.key.startsWith("connector:");
  return (
    <DetailColumn
      overline={`Hosted · ${stateWords(item)}`}
      title={item.title}
      link={{ to: "/agents", search: { app: item.key } }}
      primary={{ label: connector ? "It's off" : "Checked today", icon: "checkmark", onSelect: () => check.mutate({}), loading: check.isPending }}
      secondary={connector ? [{ label: "Still on", onSelect: () => check.mutate({ state: "on" }), disabled: check.isPending }] : undefined}
      caption="This only records that you looked. It changes nothing at the vendor."
    >
      <div className="flex flex-col gap-8">
        {item.problems.map((p) => <Banner key={p} tone="warning" size="compact" title={p} />)}
        <div className="flex flex-col">
          <FieldRow size={size} label="What to look at">{item.look}</FieldRow>
          <FieldRow size={size} label="Last checked">{item.checked ?? "Not yet"}</FieldRow>
          <FieldRow size={size} label="Due">{item.due}</FieldRow>
        </div>
        {item.repos.length > 0 && (
          <section aria-labelledby="hosted-repos" className="flex flex-col">
            <SectionHeader id="hosted-repos" title="Repos it attaches" count={item.repos.length} />
            <ul className="flex flex-col">
              {item.repos.map((r) => (
                <ListRow
                  key={r.repo}
                  render={<li />}
                  title={<span className="font-mono">{r.repo}</span>}
                  meta={[classLabel(r.persona), r.identity, r.account, `needs ${r.needs}`].filter(Boolean).join(" · ")}
                  metaStyle="label"
                  status={r.reached === true ? "Reached" : r.reached === false ? "Not reached" : "Not checked"}
                />
              ))}
            </ul>
            {mixed(item) && <p className="pt-3 type-caption text-text-secondary">It can hold personal and employer repos together. Each keeps its own account and rules.</p>}
          </section>
        )}
      </div>
    </DetailColumn>
  );
}

/** Settings › Agent tools and costs holds the switch that keeps the app's tools in every agent app. */
export function AgentToolsGroup() {
  const apps = useQuery({ queryKey: ["agent_apps", false], queryFn: () => api<AgentApp[]>("agent_apps", { endpoints: false }), staleTime: 60_000 });
  return <EntriesPanel labels={new Map((apps.data ?? []).map((a) => [a.id, a.label]))} />;
}
