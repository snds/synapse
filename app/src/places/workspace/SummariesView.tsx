// A folder's summaries and their freshness (SY-32, Stage L item L3.10; summaries are L3.3). Four
// counts first, because "how many are out of date" decides whether to act at all. Then the entries,
// out of date on top, each with its source hash then and now as short text, so "out of date" is
// always a word. Beside them, the chosen entry exactly as it sits in the folder's one generated
// file (`_summaries.json`, D250). One action rewrites the stale and missing ones, as a proposal
// reviewed under Checks › Fixes before anything is written.
import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import {
  Banner, Button, CodeBlock, FilterChip, FilterChipGroup, Metric, SectionHeader, Table, TableBody, TableCell, TableHead, TableHeader, TableRow,
  toast, useAppFrame,
} from "@unicron/ui";
import type { SummaryFolder } from "@/generated/SummaryFolder";
import type { SummaryRow } from "@/generated/SummaryRow";
import { api, type SavedProposal } from "@/lib/engine";
import { ListRead } from "@/shared/list-states";
import { entryText, entryWords, folderOrder, lastWritten, regenerateWords, shortHash, shownFolder, staleFirst, summaryWords, toRegenerate } from "./model";
import { WORKSPACE_KEYS, summariesQuery } from "./queries";
import { Inset, WorkspaceHead } from "./WorkspaceView";

const clock = (at: string) => new Date(at).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
const day = (at: string) => new Date(at).toLocaleDateString("en-GB", { day: "numeric", month: "short" });
const when = (at: string | null) => (at && !Number.isNaN(new Date(at).getTime()) ? `${day(at)} ${clock(at)}` : "Never");

/** The four counts. */
function Counts({ f }: { f: SummaryFolder }) {
  const entries = f.rows.filter((r) => r.item !== ".").length;
  const written = lastWritten(f.rows);
  return (
    <div className="grid grid-cols-2 gap-6 md:grid-cols-4">
      <Metric label="Entries" value={String(entries)} delta={f.exists ? `In ${f.file}` : "No file yet"} />
      <Metric label="Current" value={String(f.fresh)} delta="Match their source" />
      <Metric label="Out of date" value={String(f.stale)} delta="Source changed since" />
      <Metric label="Generated" value={written ? clock(written) : "Never"} delta={written ? day(written) : "Nothing written yet"} />
    </div>
  );
}

/** The entries, out of date first. */
function Entries({ rows, open, onOpen }: { rows: SummaryRow[]; open?: SummaryRow; onOpen: (r: SummaryRow) => void }) {
  return (
    <Table label="Summaries, out of date first" selectable>
      <colgroup>
        <col className="w-44" />
        <col />
        <col className="w-36" />
        <col className="w-28" />
      </colgroup>
      <TableHeader>
        <TableRow>
          <TableHead>Item</TableHead>
          <TableHead>Source hash: then // now</TableHead>
          <TableHead>Written</TableHead>
          <TableHead>Summary</TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        {rows.map((r) => (
          <TableRow key={r.item} selected={open?.item === r.item} onClick={() => onOpen(r)}>
            <TableCell>{r.item === "." ? "This folder" : r.item}</TableCell>
            <TableCell>{`${shortHash(r.recorded_hash)} // ${shortHash(r.current_hash)}`}</TableCell>
            <TableCell>{when(r.written)}</TableCell>
            <TableCell>{summaryWords(r.state)}</TableCell>
          </TableRow>
        ))}
      </TableBody>
    </Table>
  );
}

export function SummariesView({ folder: asked, entry }: { folder?: string; entry?: string }) {
  const frame = useAppFrame();
  const navigate = useNavigate();
  const queries = useQueryClient();
  const q = useQuery(summariesQuery);
  const [saving, setSaving] = useState(false);
  const folders = q.data?.folders ?? [];
  const f = shownFolder(folders, asked);
  const rows = f ? staleFirst(f.rows) : [];
  const open = rows.find((r) => r.item === entry) ?? rows[0];
  const go = (search: Record<string, string | undefined>) =>
    void navigate({ to: "/workspace", search: (prev) => ({ ...prev, tab: "summaries" as const, ...search }), replace: true });

  const regenerate = async () => {
    if (!f) return;
    setSaving(true);
    try {
      const saved = await api<SavedProposal | null>("summaries_propose", { folders: [f.folder] });
      await Promise.all([...WORKSPACE_KEYS, "proposals"].map((key) => queries.invalidateQueries({ queryKey: [key] })));
      if (!saved) toast("Nothing to change.");
      else void navigate({ to: "/health", search: { tab: "fixes", fix: saved.id } });
    } catch (e) {
      toast.error(`Nothing was saved: ${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setSaving(false);
    }
  };

  return (
    <>
      <WorkspaceHead
        overline="Workspace // Summaries"
        title={f?.folder ?? "Summaries"}
        sub="One-line summaries and overviews for every item in this folder."
        actions={f && <Button loading={saving} disabled={toRegenerate(f) + f.orphan === 0} onClick={() => void regenerate()}>{regenerateWords(f)}</Button>}
      />
      <Inset>
        <ListRead
          name="Summaries"
          loadingLabel="Reading the summaries"
          read={q}
          empty={!!q.data && folders.length === 0}
          emptyWords={{ title: "No folders to summarise.", body: "Summaries are made for the folders that hold your workspace's own items." }}
          failedTitle="Couldn't read the summaries"
        >
          {f && (
            <div className="flex flex-col gap-8">
              {folders.length > 1 && (
                <FilterChipGroup label="Folder" scroll value={f.folder} onValueChange={(v) => go({ summaries: v, entry: undefined })}>
                  {folderOrder(folders).map((x) => (
                    <FilterChip key={x.folder} value={x.folder} count={x.stale + x.missing} keepCase>{x.folder}</FilterChip>
                  ))}
                </FilterChipGroup>
              )}
              <Counts f={f} />
              {f.problems.length > 0 && <Banner tone="warning" title="Some entries don't read" body={f.problems.join(" ")} />}
              <div className={frame.layout === "expanded" ? "grid grid-cols-[minmax(0,1fr)_--spacing(105)] gap-10" : "flex flex-col gap-8"}>
                <section aria-label="Entries" className="flex min-w-0 flex-col gap-3">
                  <SectionHeader title="Out of date first" count={rows.length} />
                  <Entries rows={rows} open={open} onOpen={(r) => go({ summaries: f.folder, entry: r.item })} />
                </section>
                {open && (
                  <section aria-label="The chosen entry" className="flex min-w-0 flex-col gap-4">
                    <SectionHeader title={`Entry // ${open.item === "." ? "this folder" : open.item}`} />
                    <CodeBlock label={`${f.file} // ${open.item}`} code={entryText(open)} language="json" copyLabel="Copy the entry" wrap />
                    <p className="type-body text-text-secondary">{entryWords(open)}</p>
                  </section>
                )}
              </div>
            </div>
          )}
        </ListRead>
      </Inset>
    </>
  );
}
