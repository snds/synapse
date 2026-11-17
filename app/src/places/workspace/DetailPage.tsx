// An item's page (SY-31, Stage L item L3.10): what it does, what an agent will actually read, and
// whether it can be trusted. It leads with the L0 line and the L1 overview, because that is what
// an agent reads first. Then the directions in read order, each step's hash in words, so a moved
// or edited file shows without opening anything. Beside them, the facts that decide trust: where
// it came from, its version, its token cost, the dates it holds between, and what it contradicts.
// "Ask about this" opens the chat scoped to the item rather than putting a chat box on the page.
import { useQuery } from "@tanstack/react-query";
import { Banner, Button, FieldRow, FieldRowValue, ListRow, SectionHeader, useAppFrame } from "@unicron/ui";
import type { IndexItem } from "@/generated/IndexItem";
import { ListRead } from "@/shared/list-states";
import { hrefTo } from "@/shell/nav";
import { useChat } from "@/shell/chat/ChatPanel";
import {
  cameFrom, depthWords, directionTokens, kindLabel, kindOne, shortHash, stateWords, stepFault, stepWords, summaryWords, targetName, tokenWords,
  validityWords,
} from "./model";
import { directionsCheckQuery, directionsQuery, itemQuery } from "./queries";
import { Inset, WorkspaceHead } from "./WorkspaceView";

const link = (i: IndexItem) => hrefTo("/workspace", { kind: i.kind, item: i.path, from: i.source });

/** The L0 line and the L1 overview, as an agent reads them first. */
function Summary({ l0, l1, state, ours }: { l0: string | null; l1: string | null; state?: string; ours: boolean }) {
  return (
    <section aria-label="Summary" className="flex flex-col">
      <SectionHeader title="Summary // L0 one line, L1 overview" />
      {!ours ? (
        <p className="type-body py-4 text-text-secondary">Only your workspace's own items have summaries.</p>
      ) : (
        <>
          <FieldRow size="stacked" label="L0 // one line" meta={state}>
            <FieldRowValue truncate="wrap">{l0 ?? "None yet."}</FieldRowValue>
          </FieldRow>
          <FieldRow size="stacked" label="L1 // overview">
            <FieldRowValue truncate="wrap">{l1 ?? "None yet."}</FieldRowValue>
          </FieldRow>
        </>
      )}
    </section>
  );
}

/** The read path, step by step, with each step's hash in words. */
function Directions({ path }: { path: string }) {
  const q = useQuery(directionsQuery(path));
  const check = useQuery(directionsCheckQuery);
  const steps = q.data?.direction.steps ?? [];
  // A route file on disk for this item: its steps' hashes are checked against the files now.
  const routed = !!check.data?.files.some((f) => f === `_directions/${path}.json`);
  return (
    <section aria-label="Directions" className="flex flex-col">
      <SectionHeader title="Directions // read in this order" count={steps.length} />
      <ListRead
        name="Directions"
        loadingLabel="Reading the directions"
        read={q}
        empty={!!q.data && steps.length === 0}
        emptyWords={{ title: "No directions for this item." }}
        failedTitle="Couldn't read the directions"
      >
        <ol className="flex flex-col">
          {steps.map((s, n) => (
            <ListRow
              key={`${s.path}-${n}`}
              render={<li />}
              size="compact"
              index={String(n + 1).padStart(2, "0")}
              title={s.path}
              meta={[s.why, depthWords(s.depth), s.tokens ? tokenWords(s.tokens) : null].filter(Boolean).join(" // ")}
              status={stepWords(stepFault(check.data, path, s), routed)}
            />
          ))}
        </ol>
        {(q.data?.missing.length ?? 0) > 0 && (
          <Banner tone="warning" size="compact" title="Named but not here" body={q.data!.missing.join(", ")} />
        )}
      </ListRead>
    </section>
  );
}

export function DetailPage({ path, source }: { path: string; source?: string }) {
  const frame = useAppFrame();
  const chat = useChat();
  const q = useQuery({ ...itemQuery(source ?? "workspace", path) });
  const d = q.data;
  const item = d?.item;
  const ours = item?.source_kind === "workspace";
  const dirs = useQuery({ ...directionsQuery(path), enabled: ours });
  const tokens = dirs.data ? directionTokens(dirs.data.direction.steps) : d?.bytes != null ? Math.ceil(d.bytes / 4) : null;
  const v = d ? validityWords(d.validity) : null;
  const size = frame.phone ? "stacked" : "default";

  return (
    <>
      <WorkspaceHead
        views={false}
        overline={item ? `Workspace // ${kindLabel(item.kind)}` : "Workspace"}
        title={item?.name ?? path.split("/").pop() ?? path}
        sub={item ? `${kindOne(item.kind)} from ${item.source}. ${stateWords(item)}.` : undefined}
        actions={<Button onClick={() => chat.setOpen(true)}>Ask about this</Button>}
      />
      <Inset>
        <ListRead name="Item" loadingLabel="Reading the item" read={q} empty={false} emptyWords={{ title: "Nothing here." }} failedTitle="Couldn't read this item">
          {d && item && v && (
            <div className={frame.layout === "expanded" ? "grid grid-cols-[minmax(0,1fr)_--spacing(90)] gap-10" : "flex flex-col gap-8"}>
              <div className="flex min-w-0 flex-col gap-8">
                <Summary l0={d.summary?.l0 ?? null} l1={d.summary?.l1 ?? null} state={ours ? summaryWords(d.summary?.state) : undefined} ours={ours} />
                {ours ? <Directions path={path} /> : (
                  <section aria-label="Directions" className="flex flex-col">
                    <SectionHeader title="Directions // read in this order" />
                    <p className="type-body py-4 text-text-secondary">Directions are made for your workspace's own items.</p>
                  </section>
                )}
              </div>
              <div className="flex min-w-0 flex-col gap-8">
                <section aria-label="Source" className="flex flex-col">
                  <SectionHeader title="Source" />
                  <FieldRow size={size} label="Came from"><FieldRowValue truncate="wrap">{cameFrom(item)}</FieldRowValue></FieldRow>
                  <FieldRow size={size} label="Version">
                    <FieldRowValue truncate="wrap">{[item.version, item.hash ? shortHash(item.hash) : null].filter(Boolean).join(" // ") || "Not pinned"}</FieldRowValue>
                  </FieldRow>
                  <FieldRow size={size} label="State"><FieldRowValue>{stateWords(item)}</FieldRowValue></FieldRow>
                  {tokens != null && <FieldRow size={size} label="Token cost"><FieldRowValue>{tokenWords(tokens)}</FieldRowValue></FieldRow>}
                  {d.file && <FieldRow size={size} label="File"><FieldRowValue truncate="middle" keepEnd={12}>{d.file}</FieldRowValue></FieldRow>}
                </section>
                <section aria-label="Valid" className="flex flex-col">
                  <SectionHeader title="Valid" />
                  <FieldRow size={size} label="From"><FieldRowValue>{v.from}</FieldRowValue></FieldRow>
                  <FieldRow size={size} label="Until"><FieldRowValue>{v.until}</FieldRowValue></FieldRow>
                  {(d.validity.status !== "current" || d.validity.problem) && (
                    <FieldRow size={size} label="Today"><FieldRowValue truncate="wrap">{v.status}</FieldRowValue></FieldRow>
                  )}
                  {d.validity.superseded_by && <FieldRow size={size} label="Replaced by"><FieldRowValue truncate="wrap">{d.validity.superseded_by}</FieldRowValue></FieldRow>}
                  {d.issues.map((i) => (
                    <Banner key={i.check} tone="warning" size="compact" title={i.summary} body={i.fix} />
                  ))}
                </section>
                <section aria-label="Contradicts" className="flex flex-col">
                  <SectionHeader title="Contradicts" count={d.contradicts.length} />
                  {d.contradicts.length === 0 ? (
                    <p className="type-body py-4 text-text-secondary">Nothing.</p>
                  ) : (
                    <ul className="flex flex-col">
                      {d.contradicts.map((c) => (
                        <ListRow
                          key={c.target}
                          render={<li />}
                          size="compact"
                          title={targetName(c.target, c.item)}
                          status={c.item ? kindOne(c.item.kind) : "Not found"}
                          detail={c.item?.description ?? c.target}
                          href={c.item ? link(c.item) : undefined}
                        />
                      ))}
                    </ul>
                  )}
                </section>
              </div>
            </div>
          )}
        </ListRead>
      </Inset>
    </>
  );
}
