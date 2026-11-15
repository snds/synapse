import { useState } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import {
  Button, Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, Empty, EmptyDescription, EmptyHeader,
  EmptyMedia, EmptyTitle, Icon, Input, Label, NativeSelect, NativeSelectOption, Spinner,
} from "@unicron/ui";
import { toast } from "@unicron/ui";
import { MoreList } from "@/components/DetailSheet";
import { Page, PaneBar, SampleTag } from "@/components/Page";
import { api, SOURCE } from "@/lib/engine";
import { ACTION_LABEL, groups, leaveReasons, writes, type MergeAction, type MergeItem, type MergePlan } from "@/lib/merge";

/**
 * Import into this workspace (Stage 3 item 11, D99): another workspace, or parts of one, merged
 * into this one. The service snapshots the folder and plans the merge item by item; you review the
 * clashes and near-duplicates, then it all arrives as one proposal, applied whole, with undo.
 */
export function MergeView() {
  const [asking, setAsking] = useState(false);
  const [planned, setPlanned] = useState<{ id: string; plan: MergePlan } | null>(null);
  const [choices, setChoices] = useState<Record<string, MergeAction>>({});
  const queries = useQueryClient();
  const apply = useMutation({
    mutationFn: () => api<{ id: string; state: string }>("merge_apply", { id: planned?.id, choices }),
    onSuccess: (saved) => {
      void queries.invalidateQueries({ queryKey: ["proposals"] });
      setPlanned(null);
      setChoices({});
      toast(`Brought in as one proposal (${saved.id}).`, {
        action: {
          label: "Undo",
          onClick: () =>
            void api("undo", { id: saved.id }).then(
              () => toast("Undone: every file is as it was."),
              (e) => toast.error(`Not undone: ${String(e)}`),
            ),
        },
      });
    },
    onError: (e) => toast.error(`Nothing written: ${String(e)}`),
  });

  return (
    <Page place="merge">
      <PaneBar className="gap-3 px-6">
        {planned && (
          <p className="min-w-0 truncate text-sm">
            From <span className="selectable font-mono text-xs">{planned.plan.source}</span>
          </p>
        )}
        <div className="flex-1" />
        {SOURCE === "sample" && <SampleTag />}
        <Button variant="outline" onClick={() => setAsking(true)}>
          <Icon name="workspace--import" /> {planned ? "Another folder…" : "Pick a folder…"}
        </Button>
      </PaneBar>
      {planned ? (
        <Plan
          plan={planned.plan}
          choices={choices}
          onChoose={(from, a) => setChoices((c) => ({ ...c, [from]: a }))}
          onApply={() => apply.mutate()}
          busy={apply.isPending}
        />
      ) : (
        <Empty>
          <EmptyHeader>
            <EmptyMedia variant="icon">
              <Icon name="workspace--import" />
            </EmptyMedia>
            <EmptyTitle>Bring another workspace into this one</EmptyTitle>
            <EmptyDescription>
              Skills, knowledge, projects and notes from another workspace or vault are placed where this workspace keeps each kind. Identical files are skipped;
              where a file differs, yours stays unless you choose otherwise. You see every item first, and it all arrives as one change you can undo.
            </EmptyDescription>
            <Button onClick={() => setAsking(true)}>
              <Icon name="workspace--import" /> Pick a folder…
            </Button>
          </EmptyHeader>
        </Empty>
      )}
      <PickFolder
        open={asking}
        onClose={() => setAsking(false)}
        onPlanned={(p) => {
          setPlanned(p);
          setChoices({});
        }}
      />
    </Page>
  );
}

function Section({ id, title, count, children }: { id: string; title: string; count: number; children: React.ReactNode }) {
  if (count === 0) return null;
  return (
    <section aria-labelledby={`merge-${id}`} className="flex flex-col gap-3 border-b px-6 py-5">
      <h2 id={`merge-${id}`} className="text-sm font-semibold">
        {title} <span className="font-normal tabular-nums text-muted-foreground">{count.toLocaleString()}</span>
      </h2>
      {children}
    </section>
  );
}

function Choice({ item, value, onChoose }: { item: MergeItem; value: MergeAction; onChoose: (a: MergeAction) => void }) {
  const options = item.choices.length > 0 ? item.choices : [item.action];
  return (
    <li className="grid grid-cols-[minmax(0,1fr)_16rem] items-center gap-3 px-3 py-2">
      <span className="min-w-0">
        <span className="block truncate font-mono text-xs">{item.to ?? item.from}</span>
        <span className="block truncate text-xs text-muted-foreground">
          from {item.from} · {item.reason}
          {value === "keep-both" && item.beside && ` · theirs goes to ${item.beside}`}
        </span>
      </span>
      <NativeSelect aria-label={`What happens to ${item.from}`} value={value} onChange={(e) => onChoose(e.target.value as MergeAction)}>
        {options.map((a) => (
          <NativeSelectOption key={a} value={a}>
            {ACTION_LABEL[a]}
          </NativeSelectOption>
        ))}
      </NativeSelect>
    </li>
  );
}

function Plan({ plan, choices, onChoose, onApply, busy }: {
  plan: MergePlan;
  choices: Record<string, MergeAction>;
  onChoose: (from: string, a: MergeAction) => void;
  onApply: () => void;
  busy: boolean;
}) {
  const g = groups(plan.items);
  const n = writes(plan.items, choices);
  const of = (i: MergeItem) => choices[i.from] ?? i.action;
  return (
    <div className="min-h-0 flex-1 overflow-y-auto">
      <PaneBar className="h-auto min-h-12 flex-wrap gap-3 px-6 py-1.5">
        <p className="min-w-0 flex-1 text-sm">
          {n.toLocaleString()} {n === 1 ? "file" : "files"} to write, {g.identical.length.toLocaleString()} already here, {g.leave.length.toLocaleString()} staying
          with the source{g.held.length > 0 && `, ${g.held.length} held back`}. It arrives as one change you can undo.
        </p>
        <Button disabled={n === 0 || busy} onClick={onApply}>
          {busy ? <Spinner /> : <Icon name="workspace--import" />} Bring it in
        </Button>
      </PaneBar>
      <Section id="inbox" title="Looks like something you have" count={g.inbox.length}>
        <p className="text-xs text-muted-foreground">Brought in beside yours by default. An agent, or you, can judge whether they're the same.</p>
        <ul className="divide-y rounded-md border">
          {g.inbox.map((i) => (
            <Choice key={i.from} item={i} value={of(i)} onChoose={(a) => onChoose(i.from, a)} />
          ))}
        </ul>
      </Section>
      <Section id="clashes" title="Different from yours" count={g.clashes.length}>
        <ul className="divide-y rounded-md border">
          {g.clashes.map((i) => (
            <Choice key={i.from} item={i} value={of(i)} onChoose={(a) => onChoose(i.from, a)} />
          ))}
        </ul>
      </Section>
      <Section id="adds" title="New here" count={g.adds.length}>
        <MoreList
          items={g.adds}
          render={(i) => (
            <div className="flex min-w-0 items-center gap-3">
              <span className="min-w-0 flex-1">
                <span className="block truncate font-mono text-xs">{i.to}</span>
                <span className="block truncate text-xs text-muted-foreground">from {i.from}</span>
              </span>
              <div className="w-40">
                <NativeSelect aria-label={`What happens to ${i.from}`} value={of(i)} onChange={(e) => onChoose(i.from, e.target.value as MergeAction)}>
                  <NativeSelectOption value="add">{ACTION_LABEL.add}</NativeSelectOption>
                  <NativeSelectOption value="leave">{ACTION_LABEL.leave}</NativeSelectOption>
                </NativeSelect>
              </div>
            </div>
          )}
        />
      </Section>
      <Section id="held" title="Held back by your deny list" count={g.held.length}>
        <MoreList items={g.held} render={(i) => <MergeItemLine item={i} />} />
      </Section>
      <Section id="identical" title="Already here, the same" count={g.identical.length}>
        <MoreList items={g.identical} render={(i) => <MergeItemLine item={i} />} />
      </Section>
      <Section id="leave" title="Staying with the source" count={g.leave.length}>
        <ul className="flex flex-col gap-1 text-sm">
          {leaveReasons(g.leave).map(([why, count]) => (
            <li key={why}>
              <span className="tabular-nums">{count.toLocaleString()}</span> <span className="text-muted-foreground">· {why}</span>
            </li>
          ))}
        </ul>
      </Section>
    </div>
  );
}

function MergeItemLine({ item }: { item: MergeItem }) {
  return (
    <span className="block min-w-0">
      <span className="block truncate font-mono text-xs">{item.to ?? item.from}</span>
      <span className="block truncate text-xs text-muted-foreground">{item.reason}</span>
    </span>
  );
}

function PickFolder({ open, onClose, onPlanned }: { open: boolean; onClose: () => void; onPlanned: (p: { id: string; plan: MergePlan }) => void }) {
  const [source, setSource] = useState("");
  const plan = useMutation({
    mutationFn: () => api<{ id: string; plan: MergePlan }>("merge_plan", { source: source.trim() }),
    onSuccess: (p) => {
      onPlanned(p);
      setSource("");
      onClose();
    },
    onError: (e) => toast.error(`Couldn't plan it: ${String(e)}`),
  });
  return (
    <Dialog open={open} onOpenChange={(next) => !next && onClose()} closeOnOutsideClick={false}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Import into this workspace</DialogTitle>
          <DialogDescription>
            The app takes a read-only snapshot of the folder and plans where each file goes here. Nothing is written until you bring it in, and nothing in the other
            folder is ever written.
          </DialogDescription>
        </DialogHeader>
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="merge-source">The folder's full path</Label>
          <Input
            id="merge-source"
            value={source}
            onChange={(e) => setSource(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && source.trim() && !plan.isPending) plan.mutate();
            }}
            placeholder="/Users/you/Documents/Research vault"
          />
        </div>
        <DialogFooter>
          <Button variant="outline" onClick={onClose}>Cancel</Button>
          <Button disabled={!source.trim() || plan.isPending} onClick={() => plan.mutate()}>
            {plan.isPending ? <Spinner /> : <Icon name="workspace--import" />} Plan the merge
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
