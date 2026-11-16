import { useEffect, useState } from "react";
import { useNavigate, useSearch } from "@tanstack/react-router";
import brand from "@brand/brand.json";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import {
  AdaptiveDialog, AppFrameColumn, AppFrameInset, Button, EmptyState, ListRow, NativeSelect, NativeSelectOption, SectionHeader, Skeleton, TextField, toast, useAppFrame,
} from "@unicron/ui";
import { api } from "@/lib/engine";
import { ACTION_LABEL, groups, leaveReasons, writes, type MergeAction, type MergeItem, type MergePlan } from "@/lib/merge";
import { counted } from "@/lib/remedy";
import { PlaceHead } from "@/shared/PlaceHead";
import { useWorkspaceList } from "@/shell/workspaces";

/** How many rows a long group shows before "Show more". */
const STEP = 20;

/**
 * Import into this workspace (Stage 3 item 11, D99; the briefs' Y-24): another workspace, or parts
 * of one, merged into this one. The service snapshots the folder and plans the merge item by item;
 * you read the plan by group and change any choice, then it all arrives as one proposal, applied
 * whole, with undo. One column of 720, its footer's primary the one way to write.
 */
export function MergeView() {
  const [asking, setAsking] = useState(false);
  const [planned, setPlanned] = useState<{ id: string; plan: MergePlan } | null>(null);
  const [choices, setChoices] = useState<Record<string, MergeAction>>({});
  const [failed, setFailed] = useState("");
  const { name: workspace } = useWorkspaceList();
  const queries = useQueryClient();
  const apply = useMutation({
    mutationFn: () => api<{ id: string; state: string }>("merge_apply", { id: planned?.id, choices }),
    onSuccess: (saved) => {
      const n = planned ? writes(planned.plan.items, choices) : 0;
      void queries.invalidateQueries({ queryKey: ["proposals"] });
      setPlanned(null);
      setChoices({});
      setFailed("");
      toast(`Brought in ${counted(n, "file")}`, {
        action: {
          label: "Undo",
          onClick: () =>
            void api("undo", { id: saved.id }).then(
              () => toast("Undone"),
              (e) => toast.error(`Not undone: ${String(e)}`),
            ),
        },
      });
    },
    onError: (e) => setFailed(`Nothing written: ${String(e)}`),
  });
  const source = planned?.plan.source.split(/[\\/]/).filter(Boolean).pop();
  // Arriving with a folder named (Import a folder → "Into {workspace}", `/merge?path=`): plan it at once.
  const { path } = useSearch({ from: "/merge" });
  const navigate = useNavigate({ from: "/merge" });
  const fromLink = useMutation({
    mutationFn: (source: string) => api<{ id: string; plan: MergePlan }>("merge_plan", { source }),
    onSuccess: (p) => {
      setPlanned(p);
      setChoices({});
    },
  });
  useEffect(() => {
    if (!path || planned || fromLink.isPending || fromLink.isError) return;
    fromLink.mutate(path);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [path]);

  return (
    <AppFrameColumn>
      <PlaceHead
        // The source folder's name goes in the overline: a folder name is one long word, which a
        // display title can't wrap on a phone.
        overline={[workspace ? `Import into ${workspace}` : "Import", source, planned?.plan.source_dialect].filter(Boolean).join(" // ")}
        title="Import into this workspace"
        actions={planned ? <Button variant="secondary" onClick={() => setAsking(true)}>Another folder</Button> : undefined}
      />
      <AppFrameInset>
        <div className="flex max-w-180 flex-col gap-8 pb-8">
          {fromLink.isPending ? (
            <div role="status" className="flex flex-col gap-3">
              <p className="type-body text-text-label">Planning where each file goes</p>
              <Skeleton variant="row" />
            </div>
          ) : fromLink.isError && !planned ? (
            <EmptyState
              tone="critical"
              overline="Import // not planned"
              title="Couldn't plan it."
              body={String(fromLink.error)}
              actionLabel="Try again"
              onAction={() => path && fromLink.mutate(path)}
            />
          ) : planned ? (
            <Plan
              plan={planned.plan}
              choices={choices}
              onChoose={(from, a) => setChoices((c) => ({ ...c, [from]: a }))}
              onApply={() => apply.mutate()}
              onCancel={() => {
                if (path) void navigate({ search: {}, replace: true });
                setPlanned(null);
                setChoices({});
                setFailed("");
              }}
              busy={apply.isPending}
              failed={failed}
            />
          ) : (
            <EmptyState
              overline="Import // 000"
              title="Bring another workspace into this one."
              body="Skills, knowledge, projects and notes from another workspace or vault go where this workspace keeps each kind. You see every item first, and it all arrives as one change you can undo."
              actionLabel="Pick a folder"
              onAction={() => setAsking(true)}
            />
          )}
        </div>
      </AppFrameInset>
      <PickFolder
        open={asking}
        onClose={() => setAsking(false)}
        onPlanned={(p) => {
          setPlanned(p);
          setChoices({});
        }}
      />
    </AppFrameColumn>
  );
}

/** One group of the plan: a folding section with its count (Y-24). A group with nothing in it is left out. */
function Group({ title, count, open, caption, children }: { title: string; count: number; open: boolean; caption?: string; children: React.ReactNode }) {
  if (count === 0) return null;
  return (
    <section aria-label={title} className="flex flex-col">
      <SectionHeader title={title} count={count} collapsible defaultOpen={open}>
        <div className="flex flex-col pt-3">
          {caption && <p className="type-caption pb-3 text-text-label">{caption}</p>}
          {children}
        </div>
      </SectionHeader>
    </section>
  );
}

/** A group's rows, a page at a time. */
function Rows<T>({ items, render }: { items: T[]; render: (item: T) => React.ReactNode }) {
  const [shown, setShown] = useState(STEP);
  const rest = items.length - shown;
  return (
    <>
      <ul className="flex flex-col">{items.slice(0, shown).map(render)}</ul>
      {rest > 0 && (
        <div className="pt-3">
          <Button variant="ghost" size="sm" onClick={() => setShown(shown + STEP * 5)}>Show {Math.min(rest, STEP * 5).toLocaleString("en-US")} more</Button>
        </div>
      )}
    </>
  );
}

/** A row with a choice: where it comes from and where it goes, its reason, and what happens to it. */
function ChoiceRow({ item, value, onChoose }: { item: MergeItem; value: MergeAction; onChoose: (a: MergeAction) => void }) {
  const options = item.choices.length > 0 ? item.choices : [item.action];
  return (
    <ListRow
      render={<li />}
      title={<span className="font-mono">{item.to && item.to !== item.from ? `${item.from} → ${item.to}` : item.from}</span>}
      meta={[item.node_type, item.reason, value === "keep-both" && item.beside ? `theirs goes to ${item.beside}` : null].filter(Boolean).join(" // ")}
      metaStyle="label"
      action={
        <NativeSelect aria-label={`What happens to ${item.from}`} value={value} onChange={(e) => onChoose(e.target.value as MergeAction)}>
          {options.map((a) => (
            <NativeSelectOption key={a} value={a}>{ACTION_LABEL[a]}</NativeSelectOption>
          ))}
        </NativeSelect>
      }
    />
  );
}

/** A row to read: the file and why it is where it is. */
function ReadRow({ item }: { item: MergeItem }) {
  return <ListRow render={<li />} title={<span className="font-mono">{item.to ?? item.from}</span>} meta={item.reason} metaStyle="label" />;
}

function Plan({ plan, choices, onChoose, onApply, onCancel, busy, failed }: {
  plan: MergePlan;
  choices: Record<string, MergeAction>;
  onChoose: (from: string, a: MergeAction) => void;
  onApply: () => void;
  onCancel: () => void;
  busy: boolean;
  failed: string;
}) {
  const frame = useAppFrame();
  const g = groups(plan.items);
  const n = writes(plan.items, choices);
  const of = (i: MergeItem) => choices[i.from] ?? i.action;
  const choice = (i: MergeItem) => <ChoiceRow key={i.from} item={i} value={of(i)} onChoose={(a) => onChoose(i.from, a)} />;
  return (
    <>
      <p className="type-body text-text-secondary">Nothing is written until you bring it in. Nothing in the other folder is written at all.</p>
      <Group title="Looks like something you have" count={g.inbox.length} open caption="Brought in beside yours by default. You, or an agent, can judge whether they're the same.">
        <Rows items={g.inbox} render={choice} />
      </Group>
      <Group title="Different from yours" count={g.clashes.length} open>
        <Rows items={g.clashes} render={choice} />
      </Group>
      <Group title="New here" count={g.adds.length} open>
        <Rows items={g.adds} render={(i) => <ChoiceRow key={i.from} item={{ ...i, choices: ["add", "leave"] }} value={of(i)} onChoose={(a) => onChoose(i.from, a)} />} />
      </Group>
      <Group title="Held back by your deny list" count={g.held.length} open={false}>
        <Rows items={g.held} render={(i) => <ReadRow key={i.from} item={i} />} />
      </Group>
      <Group title="Already here, the same" count={g.identical.length} open={false}>
        <Rows items={g.identical} render={(i) => <ReadRow key={i.from} item={i} />} />
      </Group>
      <Group title="Staying with the source" count={g.leave.length} open={false}>
        <ul className="flex flex-col">
          {leaveReasons(g.leave).map(([why, count]) => (
            <ListRow key={why} render={<li />} title={why} status={counted(count, "file")} />
          ))}
        </ul>
      </Group>
      {/* The footer: Cancel, then the one primary. On a desktop it stays in view at the foot of the column; on a phone it ends the page, full width. */}
      <div data-slot="merge-footer" className={frame.phone ? "flex flex-col gap-3 pt-6" : "sticky bottom-0 z-10 flex flex-wrap items-center justify-end gap-3 border-t bg-background py-4"}>
        {failed && <p role="alert" className="type-caption min-w-0 flex-1 text-critical-text">{failed}</p>}
        <Button variant="secondary" block={frame.phone} onClick={onCancel}>Cancel</Button>
        <Button block={frame.phone} loading={busy} disabled={n === 0} disabledReason={n === 0 ? "Nothing is chosen to bring in." : undefined} onClick={onApply}>
          Bring in {counted(n, "file")}
        </Button>
      </div>
    </>
  );
}

/** The folder to read: one field, then the plan (Y-23's first step, "Into {workspace}"). */
function PickFolder({ open, onClose, onPlanned }: { open: boolean; onClose: () => void; onPlanned: (p: { id: string; plan: MergePlan }) => void }) {
  const [source, setSource] = useState("");
  const [error, setError] = useState("");
  const plan = useMutation({
    mutationFn: () => api<{ id: string; plan: MergePlan }>("merge_plan", { source: source.trim() }),
    onSuccess: (p) => {
      onPlanned(p);
      setSource("");
      setError("");
      onClose();
    },
    onError: (e) => setError(String(e)),
  });
  const go = () => {
    if (!source.trim()) return setError("Give the folder's full path.");
    if (!plan.isPending) plan.mutate();
  };
  return (
    <AdaptiveDialog
      open={open}
      onOpenChange={(next) => !next && onClose()}
      size="form"
      overline="Import"
      title="Import into this workspace"
      description={`${brand.name} takes a read-only snapshot of the folder and plans where each file goes here. Nothing is written until you bring it in.`}
      closeOnOutsideClick={!source}
      footer={
        <>
          <Button variant="secondary" onClick={onClose}>Cancel</Button>
          <Button loading={plan.isPending} onClick={go}>Continue</Button>
        </>
      }
    >
      <TextField
        label="The folder's full path"
        value={source}
        onChange={(e) => {
          setSource(e.target.value);
          setError("");
        }}
        onKeyDown={(e) => {
          if (e.key === "Enter") go();
        }}
        placeholder="/Users/you/Documents/Research vault"
        error={error || undefined}
        autoComplete="off"
        spellCheck={false}
      />
    </AdaptiveDialog>
  );
}
