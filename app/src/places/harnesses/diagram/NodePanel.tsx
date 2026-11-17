// The harness diagram's side column (Figma "Synapse — Stage L designs", page 05 Harnesses).
//
// NodePanel (L4.7, SY-41 `8:13721`): the chosen node, as its kind needs (lib/harness-panel's
// `nodeFacts`), each fact a Field Row; its edges in words; then Open the file (a peek over the
// diagram) and Ask about this (the chat, scoped to the node until the address changes).
//
// GatePanel (L4.5, SY-43 `8:16678`): a node the run stopped at. The screen's one Needs You block
// leads with why it stopped and the ways out: Fix (the chat, with the fix drafted for the person
// to send) and Override (a person's decision with their reason, recorded by `harness_decide`, the
// gate's own decision flow; it counts the next time the run is gated). A criterion only a person
// decides gets It meets this and It doesn't. Under it, the evidence: each thing the check found.
// Synapse's write pause on the work step shows the same way, without the block: no one decides it.
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Button, ConfirmDialog, FieldRow, FieldRowValue, Icon, NeedsYou, SectionHeader, Table, TableBody, TableCell, TableHead, TableHeader, TableRow, Textarea, toast,
} from "@unicron/ui";
import { useId, useState } from "react";
import type { HarnessGraph, HarnessNode } from "@/lib/harness-diagram";
import { decidedWords, edgeLines, fixPrompt, holdSource, nodeChatScope, nodeFacts, overrideReason, panelOverline, type Hold } from "@/lib/harness-panel";
import { clock } from "@/lib/harness-run";
import type { HarnessRow } from "@/lib/harnesses";
import { api, fileQuery } from "@/lib/engine";
import { useChat } from "@/shell/chat/ChatPanel";
import { useOpenPeek } from "@/shared/peek/open";
import { itemQuery } from "@/places/workspace/queries";

/** The column both panels sit in: SY-41's 320px panel on the right. */
function Column({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <section aria-label={label} className="flex w-full shrink-0 flex-col gap-3 rounded-sm border border-line-rule bg-surface-raised px-5 py-4 lg:w-[320px]">
      {children}
    </section>
  );
}

function Head({ overline, title }: { overline: string; title: string }) {
  return (
    <>
      <p className="type-overline text-text-label">{overline}</p>
      <h2 className="type-subtitle text-text-body">{title}</h2>
    </>
  );
}

/** A fact as a stacked Field Row, its value wrapping: paths and sentences both read in full. */
function Fact({ label, value }: { label: string; value: string }) {
  return (
    <FieldRow size="stacked" label={label}>
      <FieldRowValue truncate="wrap">{value}</FieldRowValue>
    </FieldRow>
  );
}

/** The node's edges, each in words, under a section header with their count. */
function Edges({ graph, node }: { graph: HarnessGraph; node: HarnessNode }) {
  const lines = edgeLines(graph, node.id);
  if (lines.length === 0) return null;
  return (
    <div className="flex flex-col gap-2">
      <SectionHeader title="Edges" count={lines.length} level={3} />
      <ul className="flex flex-col gap-1">
        {lines.map((l) => (
          <li key={l.id} className="type-caption text-text-secondary">
            {l.words}
          </li>
        ))}
      </ul>
    </div>
  );
}

/** Open the file (a peek over the diagram) and Ask about this (the chat, scoped to the node). */
function Actions({ node, harness, harnessFile }: { node: HarnessNode; harness: string; harnessFile?: string | null }) {
  const chat = useChat();
  const openPeek = useOpenPeek();
  const scope = nodeChatScope(node, { id: harness, file: harnessFile });
  return (
    <div className="flex flex-col gap-2">
      {node.path && (
        <Button variant="outline" block onClick={() => openPeek("file", node.path!)}>
          <Icon name="document" /> Open the file
        </Button>
      )}
      <Button variant="outline" block disabled={!scope} disabledReason={scope ? undefined : "This node has no file in the workspace to ask about."} onClick={() => scope && chat.ask(scope)}>
        <Icon name="chat" /> Ask about this
      </Button>
    </div>
  );
}

/**
 * SY-41's node panel. `state` is the node's run state on the last-run view (`ran`, `skipped`),
 * shown in the overline; on the design view the node is just selected.
 */
export function NodePanel({ graph, node, state, harnessFile }: { graph: HarnessGraph; node: HarnessNode; state?: string; harnessFile?: string | null }) {
  const read = node.kind === "read" && !!node.path;
  const file = useQuery({ ...fileQuery(node.path ?? ""), enabled: read });
  const item = useQuery({ ...itemQuery(node.from && node.from !== "built in" ? node.from : "workspace", node.path ?? ""), enabled: read, retry: false });
  const l1 = item.data?.summary?.l1;
  return (
    <Column label={`${node.title}: details`}>
      <Head overline={panelOverline(node, state)} title={node.title} />
      <div className="flex flex-col">
        {nodeFacts(node, { hash: file.data?.file?.hash }).map((f) => (
          <Fact key={f.label} label={f.label} value={f.value} />
        ))}
        {l1 && <Fact label="L1 summary" value={l1} />}
      </div>
      <Edges graph={graph} node={node} />
      <Actions node={node} harness={graph.harness} harnessFile={harnessFile} />
    </Column>
  );
}

/** Override: the person's reason, then the decision through the gate's own flow. */
function OverrideDialog({ open, onOpenChange, gate, onConfirm, error }: { open: boolean; onOpenChange: (o: boolean) => void; gate: string; onConfirm: (note: string) => Promise<unknown>; error?: string }) {
  const [text, setText] = useState("");
  const id = useId();
  const reason = overrideReason(text);
  return (
    <ConfirmDialog
      open={open}
      onOpenChange={(o) => {
        onOpenChange(o);
        if (!o) setText("");
      }}
      overline={`Override // ${gate}`}
      title="Pass this gate anyway?"
      description="Your decision is recorded with your reason, and overrides are counted. It takes effect the next time the run is gated."
      confirmLabel="Override"
      confirmDisabled={!reason.ok}
      disabledReason={reason.ok ? undefined : reason.why}
      error={error}
      onConfirm={() => (reason.ok ? onConfirm(reason.note) : undefined)}
    >
      <div className="flex flex-col gap-2">
        <label htmlFor={id} className="type-overline text-text-label">
          Why
        </label>
        <Textarea id={id} rows={3} value={text} onChange={(e) => setText(e.target.value)} />
      </div>
    </ConfirmDialog>
  );
}

/**
 * SY-43's gate panel: why the run stopped here, the ways out, and the evidence. `hold` comes from
 * the run's own record; `run` is the run a decision is recorded on.
 */
export function GatePanel({ graph, node, hold, run, work, harness, harnessFile }: {
  graph: HarnessGraph;
  node: HarnessNode;
  hold: Hold;
  run: string;
  /** The file the run's work was written to (`workFile`): Fix starts the chat there. */
  work?: string | null;
  harness?: HarnessRow;
  harnessFile?: string | null;
}) {
  const queries = useQueryClient();
  const chat = useChat();
  const [overriding, setOverriding] = useState(false);
  const [error, setError] = useState<string | undefined>();
  const decide = useMutation({
    mutationFn: (v: { result: "pass" | "fail"; note?: string }) => api("harness_decide", { run, criterion: hold.criterion, ...v }),
    onSuccess: (_, v) => {
      void queries.invalidateQueries({ queryKey: ["harnesses"] });
      void queries.invalidateQueries({ queryKey: ["work"] });
      toast(`Recorded ${hold.criterion} as ${v.result === "pass" ? "passed" : "failed"}. It counts the next time the run is gated.`);
    },
  });
  const fixScope = nodeChatScope(node, { id: graph.harness, file: work ?? harnessFile }, fixPrompt(node, hold, harness ?? { id: graph.harness }));
  const busy = decide.isPending;
  const source = holdSource(hold, clock);
  const shut = hold.shut ?? undefined;

  const block =
    hold.kind === "gate" && !hold.decided ? (
      <NeedsYou
        title={hold.ways === "person" ? "Your decision" : "Why it stopped"}
        body={hold.why}
        announce={false}
        action={
          hold.ways === "person" ? (
            <Button variant="needs-you" disabled={busy || !!shut} disabledReason={shut} onClick={() => decide.mutate({ result: "pass" })}>
              It meets this
            </Button>
          ) : (
            <Button variant="needs-you" disabled={!fixScope} disabledReason={fixScope ? undefined : "The run wrote no file in the workspace for the chat to start from."} onClick={() => fixScope && chat.ask(fixScope)}>
              Fix with the agent
            </Button>
          )
        }
        secondaryAction={
          hold.ways === "person" ? (
            <Button variant="needs-you-text" disabled={busy || !!shut} disabledReason={shut} onClick={() => decide.mutate({ result: "fail" })}>
              It doesn't
            </Button>
          ) : (
            <Button variant="needs-you-text" disabled={busy || !!shut} disabledReason={shut} onClick={() => setOverriding(true)}>
              Override
            </Button>
          )
        }
      />
    ) : null;

  return (
    <Column label={`${node.title}: why it stopped`}>
      <Head overline={panelOverline(node, hold.decided ? "decided" : hold.kind === "pause" ? "paused" : "blocked")} title={node.title} />
      {block}
      {hold.kind === "pause" && <p className="type-body text-text-body">{hold.why}</p>}
      {hold.decided && <p className="type-body text-text-body">{decidedWords(hold.decided, hold.decided.at.slice(11, 16))}</p>}
      {hold.found.length > 0 && (
        <div className="flex flex-col gap-2">
          <SectionHeader title="Evidence" count={hold.found.length} level={3} />
          <Table label="What the check found">
            <TableHeader>
              <TableRow>
                <TableHead>What the check found</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {hold.found.map((f, i) => (
                <TableRow key={i}>
                  <TableCell>{f}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </div>
      )}
      {source && <p className="type-caption text-text-secondary">{source}</p>}
      {hold.step?.path && hold.kind === "pause" && <Fact label="File" value={hold.step.path} />}
      <Edges graph={graph} node={node} />
      <Actions node={node} harness={graph.harness} harnessFile={harnessFile} />
      {hold.ways === "override" && hold.criterion && (
        <OverrideDialog
          open={overriding}
          onOpenChange={(o) => {
            setOverriding(o);
            if (!o) setError(undefined);
          }}
          gate={hold.criterion}
          error={error}
          onConfirm={(note) =>
            decide.mutateAsync({ result: "pass", note }).catch((e: unknown) => {
              setError(`Not recorded: ${e instanceof Error ? e.message : String(e)}`);
              throw e;
            })
          }
        />
      )}
    </Column>
  );
}
