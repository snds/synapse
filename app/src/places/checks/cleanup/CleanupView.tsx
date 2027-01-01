// Checks › Clean-up (SY-53; Stage L item L6.10, D264): dead weight removed in one step, without
// judging each item.
//
// - **The result leads,** in large type: how many items are safe to remove and what removing
//   them frees, then the one primary button. Undo is promised beside it.
// - **The groups,** by rule, each with its reason. A group that archives has a box, ticked by
//   default; its items list beside it with Keep for anyone who wants one back. An item that could
//   damage the workspace is shown as already held back.
// - **The rest** (a move, a baton, a link, a combine) is one proposal per item, saved for review.
// - **From the import:** the holding area's unsure items a clear rule speaks to, each with
//   "Mark dead" (L6.9's `holding_overrule`).
//
// Nothing is red and the word is "archive": every archive keeps provenance and undoes exactly.
import { useMemo, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import brand from "@brand/brand.json";
import {
  AdaptiveMenu, AdaptiveMenuItem, AppFrameColumn, AppFrameInset, Button, Checkbox, FieldRow, FieldRowAction, FieldRowValue, ListRow, SectionHeader, toast, useAppFrame,
} from "@unicron/ui";
import type { CleanupFinding } from "@/generated/CleanupFinding";
import type { CleanupGroup } from "@/generated/CleanupGroup";
import { warpcoreCombineUrl, warpcoreSkills } from "@/lib/ask";
import { api } from "@/lib/engine";
import type { OverlapRecord } from "@/lib/combine";
import { ListRead } from "@/shared/list-states";
import { useOpenPeek } from "@/shared/peek/open";
import { useCombine } from "@/shared/combine";
import { useOpenWarpcore, useWarpcoreUrl } from "@/shared/DraftInWarpcore";
import { ChecksHead } from "../ChecksView";
import { cleanupQuery } from "./queries";
import {
  actionLabel, archiveLabel, chosen, finishedWords, freesWords, groupStatus, groupTick, heldWords, initialTicks, itemName, openGroup,
  resultWords, settleWords, tickGroup, tickable,
} from "./model";

const REFRESH = ["cleanup", "proposals", "growth", "overview", "holding"];

/** One group's row: its box (when it archives), its title, reason and size. */
function GroupRow({ g, tick, selected, onTick, onOpen }: {
  g: CleanupGroup;
  tick: boolean | "some" | null;
  selected: boolean;
  onTick: (on: boolean) => void;
  onOpen: () => void;
}) {
  return (
    <li className="flex items-center gap-3">
      {tick === null ? (
        <span className="size-5 shrink-0" aria-hidden />
      ) : (
        <Checkbox
          aria-label={`Archive ${g.title.toLowerCase()}`}
          checked={tick === true}
          indeterminate={tick === "some"}
          onCheckedChange={(on) => onTick(!!on)}
        />
      )}
      <div className="min-w-0 flex-1">
        <ListRow render={<div />} title={g.title} meta={g.reason} status={groupStatus(g)} selected={selected} onClick={onOpen} />
      </div>
    </li>
  );
}

/**
 * A combine's action. With Warpcore on this computer and skills it can take, it asks where to
 * combine them (D298); otherwise it drafts here, as always.
 */
function CombineAction({ f, label, busy, onHere }: { f: CleanupFinding; label: string; busy: boolean; onHere: () => void }) {
  const url = useWarpcoreUrl();
  const open = useOpenWarpcore();
  const skills = f.remedy.kind === "combine" ? warpcoreSkills(f.remedy.overlap as OverlapRecord) : null;
  if (!url || !skills) return <FieldRowAction loading={busy} onClick={onHere}>{label}</FieldRowAction>;
  return (
    <AdaptiveMenu title={label} align="end" trigger={<FieldRowAction loading={busy}>{label}</FieldRowAction>}>
      <AdaptiveMenuItem icon="document" onSelect={onHere}>Combine here</AdaptiveMenuItem>
      <AdaptiveMenuItem icon="launch" onSelect={() => open(warpcoreCombineUrl(url, skills, brand.name))}>Combine in Warpcore</AdaptiveMenuItem>
    </AdaptiveMenu>
  );
}

/** The open group's items: each with Keep (archives) or its own proposal (the rest). */
function GroupItems({ g, items, busy, onKeep, onAct }: {
  g: CleanupGroup;
  items: CleanupFinding[];
  busy: string | null;
  onKeep: (f: CleanupFinding, keep: boolean) => void;
  onAct: (f: CleanupFinding) => void;
}) {
  const frame = useAppFrame();
  const size = frame.phone ? "stacked" : "default";
  const shown = items.filter((f) => !f.held);
  const held = items.filter((f) => f.held);
  return (
    <section aria-label={g.title} className="flex min-w-0 flex-col">
      <SectionHeader title={g.title} count={items.length} level={3} />
      <div className="flex flex-col">
        {shown.map((f) => {
          const act = actionLabel(f);
          return (
            <FieldRow
              key={f.id}
              size={size}
              label={itemName(f)}
              action={
                act && f.remedy.kind === "combine" ? (
                  <CombineAction f={f} label={act} busy={busy === f.id} onHere={() => onAct(f)} />
                ) : act ? (
                  <FieldRowAction loading={busy === f.id} onClick={() => onAct(f)}>{act}</FieldRowAction>
                ) : (
                  <FieldRowAction loading={busy === f.id} onClick={() => onKeep(f, !f.kept)}>{f.kept ? "Kept" : "Keep"}</FieldRowAction>
                )
              }
            >
              <FieldRowValue truncate="wrap">{f.detail}</FieldRowValue>
            </FieldRow>
          );
        })}
      </div>
      {held.map((f) => (
        <p key={f.id} className="type-caption pt-3 text-text-secondary">{heldWords(f)}</p>
      ))}
    </section>
  );
}

/** The import's unsure items that a clear rule speaks to. */
function Settle({ holding, busy, onMark }: {
  holding: NonNullable<ReturnType<typeof useCleanup>["data"]>["holding"];
  busy: string | null;
  onMark: (path: string) => void;
}) {
  const frame = useAppFrame();
  if (!holding || holding.settle.length === 0) return null;
  return (
    <section aria-label="From the import" className="flex min-w-0 flex-col">
      <SectionHeader title="From the import · unsure" count={holding.settle.length} level={3} />
      <p className="type-caption pb-2 text-text-secondary">{settleWords(holding.settle.length)}.</p>
      <div className="flex flex-col">
        {holding.settle.map((x) => (
          <FieldRow
            key={x.path}
            size={frame.phone ? "stacked" : "default"}
            label={x.path.split("/").pop() ?? x.path}
            action={<FieldRowAction loading={busy === x.path} onClick={() => onMark(x.path)}>Mark dead</FieldRowAction>}
          >
            <FieldRowValue truncate="wrap">{x.why}</FieldRowValue>
          </FieldRow>
        ))}
      </div>
    </section>
  );
}

function useCleanup() {
  return useQuery(cleanupQuery);
}

export function CleanupView({ group }: { group?: string }) {
  const frame = useAppFrame();
  const navigate = useNavigate();
  const queries = useQueryClient();
  const drafting = useCombine();
  const openPeek = useOpenPeek();
  const q = useCleanup();
  const scan = q.data?.scan;
  // What the person unticked: a fresh scan (after a keep or an archive) keeps their choice.
  const [off, setOff] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState<string | null>(null);
  const findings = useMemo(() => scan?.findings ?? [], [scan]);
  const ticks = useMemo(() => {
    const all = scan ? initialTicks(scan) : new Set<string>();
    return new Set([...all].filter((id) => !off.has(id)));
  }, [scan, off]);
  const setTicks = (next: Set<string>) => setOff(new Set(findings.filter((f) => tickable(f) && !next.has(f.id)).map((f) => f.id)));
  const pick = chosen(ticks, findings);
  // The finding whose combined item an agent is drafting: its row shows the wait.
  const draftingId = findings.find((f) => f.remedy.kind === "combine" && (f.remedy.overlap as OverlapRecord).id === drafting.busy)?.id ?? null;
  const open = scan ? openGroup(scan.groups, group) : undefined;
  const refresh = () => Promise.all(REFRESH.map((key) => queries.invalidateQueries({ queryKey: [key] })));

  const run = async (key: string, what: () => Promise<void>) => {
    setBusy(key);
    try {
      await what();
    } catch (e) {
      toast.error(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(null);
    }
  };

  // The one step: one proposal for every ticked item, applied at once; undo puts it all back.
  const archive = () =>
    run("archive", async () => {
      const r = await api<{ proposal: { id: string; title: string }; archived: number }>("cleanup_archive", { ids: pick.list.map((f) => f.id) });
      await api("apply", { id: r.proposal.id });
      await refresh();
      toast(`Archived ${r.archived} ${r.archived === 1 ? "item" : "items"}`, {
        action: { label: "Undo", onClick: () => void api("undo", { id: r.proposal.id }).then(refresh) },
      });
    });

  const keep = (f: CleanupFinding, on: boolean) =>
    run(f.id, async () => {
      await api("cleanup_keep", { path: f.path, keep: on });
      await queries.invalidateQueries({ queryKey: ["cleanup"] });
    });

  const act = (f: CleanupFinding) => {
    if (f.remedy.kind === "combine") {
      drafting.combine(f.remedy.overlap as OverlapRecord);
      return;
    }
    if (f.remedy.kind === "sources") {
      void navigate({ to: "/sources" });
      return;
    }
    void run(f.id, async () => {
      const r = await api<{ proposal: { id: string; title: string } }>("cleanup_propose", { id: f.id });
      await refresh();
      toast(`Saved for review: ${r.proposal.title}.`, { action: { label: "Review", onClick: () => openPeek("proposal", r.proposal.id) } });
    });
  };

  const mark = (path: string) =>
    run(path, async () => {
      await api("holding_overrule", { id: q.data?.holding?.id, item: path, verdict: "dead" });
      await refresh();
      toast(`${path.split("/").pop()}: dead`);
    });

  const choose = (key: string) => void navigate({ to: "/health", search: (prev) => ({ ...prev, tab: "cleanup", group: key }), replace: true });
  const wide = frame.layout === "expanded";

  return (
    <AppFrameColumn>
      <div className="flex flex-col gap-8 pb-16">
        <ChecksHead waiting overline="Checks" title="Clean-up scan" sub="Items that look dead or safe to remove." />
        <AppFrameInset>
          <ListRead
            name="Clean-up scan"
            loadingLabel="Scanning the workspace"
            read={q}
            empty={!!scan && scan.findings.length === 0 && !(q.data?.holding?.settle.length)}
            emptyWords={{ title: "Nothing to clean up.", body: scan ? finishedWords(scan) : undefined }}
            failedTitle="Couldn't scan the workspace"
          >
            {scan && (
              <div className="flex flex-col gap-10">
                <section aria-label="The result" className={wide ? "flex items-end gap-10" : "flex flex-col gap-6"}>
                  <div className="flex min-w-0 flex-1 flex-col gap-2">
                    <p className="type-overline text-text-label">{finishedWords(scan)}</p>
                    <h2 className="type-display-compact text-text-body">{resultWords(pick.list.length)}</h2>
                    {pick.list.length > 0 && <p className="type-body text-text-secondary">{freesWords(pick.bytes, pick.tokens)}</p>}
                    {scan.notes.map((n) => (
                      <p key={n} className="type-caption text-text-secondary">{n}</p>
                    ))}
                  </div>
                  <div className={wide ? "flex shrink-0 flex-col items-end gap-2" : "flex flex-col items-start gap-2"}>
                    <Button
                      loading={busy === "archive"}
                      disabled={pick.list.length === 0}
                      disabledReason={pick.list.length === 0 ? "Tick a group to archive" : undefined}
                      onClick={() => void archive()}
                    >
                      {archiveLabel(pick.list.length)}
                    </Button>
                    <p className="type-caption text-text-secondary">Undo any time from the archive</p>
                  </div>
                </section>
                <div className={wide ? "grid grid-cols-[minmax(0,1fr)_--spacing(100)] items-start gap-10" : "flex flex-col gap-8"}>
                  <section aria-labelledby="cleanup-groups" className="flex min-w-0 flex-col">
                    <SectionHeader id="cleanup-groups" title="What it found · by kind" count={scan.groups.length} />
                    <ul aria-label="What it found" className="flex flex-col">
                      {scan.groups.map((g) => (
                        <GroupRow
                          key={g.key}
                          g={g}
                          tick={findings.some((f) => f.group === g.key && tickable(f)) ? groupTick(ticks, g.key, findings) : null}
                          selected={open?.key === g.key}
                          onTick={(on) => setTicks(tickGroup(ticks, g.key, findings, on))}
                          onOpen={() => choose(g.key)}
                        />
                      ))}
                    </ul>
                  </section>
                  <div className="flex min-w-0 flex-col gap-8">
                    {open && <GroupItems g={open} items={findings.filter((f) => f.group === open.key)} busy={busy ?? draftingId} onKeep={keep} onAct={act} />}
                    <Settle holding={q.data?.holding} busy={busy} onMark={mark} />
                  </div>
                </div>
              </div>
            )}
          </ListRead>
        </AppFrameInset>
      </div>
    </AppFrameColumn>
  );
}
