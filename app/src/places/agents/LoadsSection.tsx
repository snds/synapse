// "What it loads" on an agent app's page (pi-desktop teardown, adopted): the rules files the app
// reads when it starts in a folder, in order, each with a budget bar, so "why didn't the agent
// follow my rule?" has an answer without opening files. It reuses the context breakdown idea for
// what the brain costs: tokens per file and in all, before the first message.
import { useQuery } from "@tanstack/react-query";
import { Badge, Banner, ListRow, NativeSelect, NativeSelectOption, SectionHeader, Spinner } from "@unicron/ui";
import { useState } from "react";
import type { AgentApp } from "@/generated/AgentApp";
import type { LoadChain } from "@/generated/LoadChain";
import { api, projectsQuery } from "@/lib/engine";
import { folderChoices, headline, rowsOf } from "./load-chain";

export function LoadsSection({ app }: { app: AgentApp }) {
  const [folder, setFolder] = useState(".");
  const projects = useQuery(projectsQuery);
  const chain = useQuery({
    queryKey: ["load_chain", app.id, folder],
    queryFn: () => api<LoadChain>("load_chain", { surface: app.id, folder }),
    staleTime: 30_000,
  });
  const choices = folderChoices((projects.data ?? []).map((p) => p.path));
  const rows = chain.data ? rowsOf(chain.data) : [];
  return (
    <section aria-labelledby="agent-loads" className="flex flex-col gap-3">
      <SectionHeader id="agent-loads" title="What it loads" count={chain.data?.files.length} />
      <NativeSelect aria-label="Starting in" value={folder} onChange={(e) => setFolder(e.target.value)}>
        {choices.map((c) => <NativeSelectOption key={c.value} value={c.value}>{c.label}</NativeSelectOption>)}
      </NativeSelect>
      {chain.isPending ? (
        <p className="flex items-center gap-2 type-caption text-text-secondary"><Spinner /> Reading sizes…</p>
      ) : chain.isError ? (
        <Banner tone="critical" size="compact" title="Couldn't work out what it loads" body={String(chain.error)} />
      ) : rows.length === 0 ? (
        <p className="type-caption text-text-secondary">No rules files here for {app.label}. It starts with nothing from this workspace.</p>
      ) : (
        <>
          {chain.data.cut > 0 && (
            <Banner tone="warning" size="compact" title={`${chain.data.cut} ${chain.data.cut === 1 ? "file is" : "files are"} cut off`} body="The end of a cut file never reaches the agent. Move what matters up, or shorten it." />
          )}
          <p className="type-caption text-text-secondary tabular-nums">{headline(chain.data)} (estimate)</p>
          <ol aria-label={`What ${app.label} loads, in order`} className="flex flex-col">
            {rows.map((r, i) => (
              <ListRow
                key={r.key}
                render={<li />}
                index={i + 1}
                title={<span className="font-mono break-all">{r.path}</span>}
                meta={r.meta}
                metaStyle="label"
                progress={r.bar && { value: r.bar.value, max: r.bar.max, tone: r.bar.tone }}
                detail={[r.bar?.label, ...r.imports.map((m) => `@${m.path}: ${m.words}`)].filter(Boolean).join(" · ") || undefined}
                badge={r.flag && <Badge tone={r.flag.tone}>{r.flag.words}</Badge>}
              />
            ))}
          </ol>
        </>
      )}
    </section>
  );
}
