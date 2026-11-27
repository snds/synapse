// Knowledge › Memory (pi-desktop teardown "memory as short entries"; harness research "memory as
// records with a budgeted load"): one row per record, whether it loads this session, the load
// against its budget, and the load exactly as the agent gets it.
import { useQuery } from "@tanstack/react-query";
import { AppFrameInset, Button, CodeBlock, Collapsible, CollapsibleContent, CollapsibleTrigger, EmptyState, ListRow, NativeSelect, NativeSelectOption, Progress, SectionHeader, Skeleton } from "@unicron/ui";
import { useState } from "react";
import type { MemoryView } from "@/generated/MemoryView";
import { api } from "@/lib/engine";
import { BUDGETS, memoryHead, recordMeta, recordStatus } from "./memory";

export function MemoryList({ selected, onOpen }: { selected?: string; onOpen: (path: string) => void }) {
  const [budget, setBudget] = useState<number>(4000);
  const memory = useQuery({ queryKey: ["memory", budget], queryFn: () => api<MemoryView>("memory", { budget }), staleTime: 30_000 });
  const v = memory.data;
  if (memory.isPending) return <><Skeleton variant="row" /><Skeleton variant="row" /></>;
  if (!v || !v.dir || v.records.length === 0) {
    return (
      <AppFrameInset>
        <EmptyState title="No memory records yet." body="A record is one short fact in its own file, in 06-context/memory/." />
      </AppFrameInset>
    );
  }
  return (
    <div className="flex flex-col gap-6 pb-6">
      <AppFrameInset>
        <div className="flex flex-col gap-3">
          <NativeSelect aria-label="Memory budget for a session" value={String(budget)} onChange={(e) => setBudget(Number(e.target.value))}>
            {BUDGETS.map((b) => <NativeSelectOption key={b} value={String(b)}>{`${b.toLocaleString("en-US")} tokens a session`}</NativeSelectOption>)}
          </NativeSelect>
          <Progress value={Math.min(v.used, v.budget)} max={v.budget} tone="budget" aria-label="Memory load against its budget" />
          <p className="type-caption text-text-secondary tabular-nums">{memoryHead(v)} (estimate)</p>
          <Collapsible>
            <CollapsibleTrigger render={<Button variant="ghost" size="sm" />}>As the agent sees it</CollapsibleTrigger>
            <CollapsibleContent>
              <CodeBlock code={v.preview || "(nothing loads)"} wrap />
            </CollapsibleContent>
          </Collapsible>
        </div>
      </AppFrameInset>
      <section aria-labelledby="memory-records" className="flex flex-col">
        <SectionHeader id="memory-records" title="Records" count={v.records.length} inset />
        <ul aria-label="Memory records, in load order" className="flex flex-col">
          {v.records.map((r) => (
            <ListRow
              key={r.path}
              render={<li />}
              title={r.name}
              meta={recordMeta(r)}
              metaStyle="label"
              detail={r.description || undefined}
              status={recordStatus(r)}
              selected={selected === r.path}
              onClick={() => onOpen(r.path)}
            />
          ))}
        </ul>
      </section>
    </div>
  );
}
