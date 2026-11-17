// Course corrections (SY-51, Stage L item L3.7, D245): what Synapse changed on its own to keep the
// workspace in line with its rules. A log table, newest first: when, what changed, the rule it
// served, and whether the next agent has read the notice. The chosen row's record stands beside it
// (SY-11's record): the notice exactly as the next agent sees it at session start, who has read
// it, where its directions stand, and an undo, because a correction that surprises the person must
// be cheap to reverse.
import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import {
  AppFrameColumn, AppFrameInset, Button, CodeBlock, FieldRow, FieldRowValue, FilterChip, FilterChipGroup, SectionHeader, Table, TableBody, TableCell, TableHead,
  TableHeader, TableRow, toast, useAppFrame,
} from "@unicron/ui";
import brand from "@brand/brand.json";
import type { Correction } from "@/generated/Correction";
import { api } from "@/lib/engine";
import { ListRead } from "@/shared/list-states";
import { useChat } from "@/shell/chat/ChatPanel";
import { ChecksHead } from "../ChecksView";
import { chips, chosen, directionsWords, readWords, readerWords, scopeWords, shown, undoWords, whenWords, type Filter } from "./model";
import { correctionsQuery } from "./queries";

/** The log: one row per correction, the chosen one marked. */
function Log({ rows, open, onOpen }: { rows: Correction[]; open?: Correction; onOpen: (c: Correction) => void }) {
  return (
    <Table label="Course corrections, newest first" selectable>
      <colgroup>
        <col className="w-32" />
        <col />
        <col className="w-56" />
        <col className="w-32" />
      </colgroup>
      <TableHeader>
        <TableRow>
          <TableHead>When</TableHead>
          <TableHead>What {brand.name} changed</TableHead>
          <TableHead>Rule it served</TableHead>
          <TableHead>Notice</TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        {rows.map((c) => (
          <TableRow key={c.id} selected={open?.id === c.id} onClick={() => onOpen(c)}>
            <TableCell>{whenWords(c.at)}</TableCell>
            <TableCell>{c.changed}</TableCell>
            <TableCell>{c.rule}</TableCell>
            <TableCell>{readWords(c)}</TableCell>
          </TableRow>
        ))}
      </TableBody>
    </Table>
  );
}

/** The chosen correction's record: its notice as the agent sees it, who has read it, and undo. */
function Record({ c }: { c: Correction }) {
  const frame = useAppFrame();
  const queries = useQueryClient();
  const chat = useChat();
  const [undoing, setUndoing] = useState(false);
  const size = frame.phone ? "stacked" : "default";
  const undo = async () => {
    if (!c.proposal) return;
    setUndoing(true);
    try {
      await api("undo", { id: c.proposal });
      await Promise.all(["corrections", "proposals", "overview"].map((key) => queries.invalidateQueries({ queryKey: [key] })));
      toast("Undone");
    } catch (e) {
      toast.error(`Nothing was put back: ${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setUndoing(false);
    }
  };
  return (
    <section aria-label="The correction's record" className="flex flex-col gap-6">
      <SectionHeader title={`Notice // ${whenWords(c.at)}`} />
      <h2 className="type-section-title">{c.changed}</h2>
      <div className="flex flex-col">
        <FieldRow size={size} label="Rule"><FieldRowValue truncate="wrap">{c.rule}</FieldRowValue></FieldRow>
        <FieldRow size={size} label="Why"><FieldRowValue truncate="wrap">{c.why}</FieldRowValue></FieldRow>
        <FieldRow size={size} label="Told to"><FieldRowValue truncate="wrap">{scopeWords(c.scope)}</FieldRowValue></FieldRow>
        <FieldRow size={size} label="Directions"><FieldRowValue truncate="wrap">{directionsWords(c)}</FieldRowValue></FieldRow>
      </div>
      <CodeBlock label={`Notice // as the next agent sees it · ${c.tokens} tok`} code={c.card.trimEnd()} copyLabel="Copy the notice" wrap />
      <SectionHeader title={`Read by // ${c.read_by.length} ${c.read_by.length === 1 ? "session" : "sessions"}`} />
      {c.read_by.length === 0 ? (
        <p className="type-body text-text-secondary">{c.state === "undone" ? "Undone before any agent read it." : "Not read yet. The next agent it tells sees it at session start."}</p>
      ) : (
        <div className="flex flex-col">
          {c.read_by.map((r) => {
            const w = readerWords(r);
            return (
              <FieldRow key={`${r.session}:${r.at}`} size={size} label={w.who}>
                {w.when}
              </FieldRow>
            );
          })}
        </div>
      )}
      <div className="flex flex-wrap gap-2">
        {c.state === "applied" && c.proposal && (
          <Button variant="secondary" loading={undoing} onClick={() => void undo()}>
            {undoWords(c)}
          </Button>
        )}
        <Button variant="secondary" onClick={() => chat.setOpen(true)}>
          Ask about this
        </Button>
      </div>
    </section>
  );
}

export function CorrectionsView({ correction }: { correction?: string }) {
  const frame = useAppFrame();
  const navigate = useNavigate();
  const q = useQuery(correctionsQuery);
  const [filter, setFilter] = useState<Filter>("all");
  const all = q.data?.corrections ?? [];
  const rows = shown(all, filter);
  const open = chosen(all, correction) ?? rows[0];
  const pick = (c: Correction) => void navigate({ to: "/health", search: (prev) => ({ ...prev, tab: "corrections", correction: c.id }), replace: true });

  return (
    <AppFrameColumn>
      <div className="flex flex-col gap-8 pb-16">
        <ChecksHead waiting overline="Checks" title="Course corrections" sub={`Changes ${brand.name} made to keep the workspace in line with your rules.`} />
        <AppFrameInset>
          <ListRead
            name="Course corrections"
            loadingLabel="Reading the corrections"
            read={q}
            empty={!!q.data && all.length === 0}
            emptyWords={{ title: "No corrections yet.", body: `When ${brand.name} changes something to keep the workspace in line with a rule, it shows here with its notice.` }}
            failedTitle="Couldn't read the corrections"
          >
            <div className={frame.layout === "expanded" ? "grid grid-cols-[minmax(0,1fr)_--spacing(96)] gap-10" : "flex flex-col gap-8"}>
              <div className="flex min-w-0 flex-col gap-4">
                <FilterChipGroup label="Show" scroll value={filter} onValueChange={(v) => setFilter(v as Filter)}>
                  {chips(all).map((c) => (
                    <FilterChip key={c.value} value={c.value} count={c.count} keepCase={c.value.startsWith("project:")}>
                      {c.label}
                    </FilterChip>
                  ))}
                </FilterChipGroup>
                <Log rows={rows} open={open} onOpen={pick} />
              </div>
              {open && <Record c={open} />}
            </div>
          </ListRead>
        </AppFrameInset>
      </div>
    </AppFrameColumn>
  );
}
