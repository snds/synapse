// Checks › Fixes (the briefs' Y-09, "The Fixes view"): every fix drafted for the workspace's
// checks, waiting ones first, beside the one review pattern (shared/review). The chips split the
// list into what waits, what was applied, and what is closed (rejected, undone, replaced). A
// harness change is reviewed under Harnesses (the drawn Review), so it isn't listed here; an old
// link to one here goes there.
//
// No swipe decides: a right swipe opens, as a tap does (contract 6.4; Y-09, "Gestures").
import { useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { AppFrameInset, FilterChip, FilterChipGroup, TruncatedText, useAppFrame } from "@unicron/ui";
import { growthQuery, proposalsQuery, type SavedProposal } from "@/lib/engine";
import type { GrowthItem } from "@/generated/GrowthItem";
import { byId, loopFacts, loopStatus } from "@/shared/review/growth";
import { Gone, ListDetail, NothingChosen, choosesFirst, useAddressSelection, useCopyItemLink } from "@/shared/list-detail";
import { ListRead } from "@/shared/list-states";
import { harnessesQuery } from "@/shared/queries";
import { ProposalReview, STATUS_WORD, asState, byReviewOrder, chipOf, fixesOf, reviewAddress, rowMeta, count3, useFiledBy, type Chip } from "@/shared/review";
import { RowWithActions } from "@/shared/row-actions";
import { usePlaceFact } from "@/shell/Shell";
import { ChecksHead } from "../ChecksView";
import { ClockTime, metaLine } from "@/shared/ClockTime";

const CHIP_WORD: Record<Chip, string> = { waiting: "Waiting", applied: "Applied", closed: "Closed" };

/** One fix in the list: its title, `{n} FILES // {ago}` (and who filed it), its state's word. Tap or swipe right to open. */
function FixRow({ p, loop, selected, onOpen }: { p: SavedProposal; loop?: GrowthItem; selected: boolean; onOpen: () => void }) {
  const by = useFiledBy(p.id);
  const copy = useCopyItemLink({ ...reviewAddress("fix", p.id), webPath: p.files[0] });
  return (
    <RowWithActions
      title={<TruncatedText lines={2}>{p.title}</TruncatedText>}
      meta={metaLine(rowMeta({ files: p.files.length }), <ClockTime at={p.created} />, by, ...loopFacts(loop))}
      // Its place in the growth loop (L7.1, SY-52): on trial it counts the days.
      status={loopStatus(loop) ?? STATUS_WORD[asState(p.state)]}
      selected={selected}
      onClick={onOpen}
      actions={{ leading: { label: "Open", icon: "document", run: onOpen, reversible: true }, menu: [{ label: "Copy link", icon: "link", run: copy }] }}
    />
  );
}

export function FixesView({ fix }: { fix?: string }) {
  const frame = useAppFrame();
  const navigate = useNavigate();
  const proposals = useQuery(proposalsQuery);
  const harnesses = useQuery(harnessesQuery);
  const loop = byId(useQuery(growthQuery).data?.items);
  const [, select] = useAddressSelection("fix");
  const all = proposals.data ?? [];
  const fixes = byReviewOrder(fixesOf(all, harnesses.data?.proposals));
  const named = fixes.find((p) => p.id === fix);
  const harnessChange = !!fix && !!harnesses.data?.proposals.some((h) => h.id === fix);
  // The chip on show: the one picked for this address, else the open fix's own, so the open fix is
  // always in the list beside it (after Approve it moves to Applied, and the chip goes with it).
  const [picked, setPicked] = useState<{ fix?: string; chip: Chip } | null>(null);
  const chip: Chip = picked && picked.fix === fix ? picked.chip : named ? chipOf(asState(named.state)) : "waiting";
  const setChip = (c: Chip) => setPicked({ fix, chip: c });
  // A harness change is reviewed under Harnesses: an old link here lands there.
  useEffect(() => {
    if (harnessChange && fix) void navigate({ ...reviewAddress("harness", fix), replace: true } as never);
  }, [harnessChange, fix, navigate]);

  const count = (c: Chip) => fixes.filter((p) => chipOf(asState(p.state)) === c).length;
  const waiting = count("waiting");
  const rows = fixes.filter((p) => chipOf(asState(p.state)) === chip);
  // Waiting fixes come first, so beside the detail the first one opens by itself (4.0).
  const first = choosesFirst({ needsFirst: chip === "waiting" && rows.length > 0, split: frame.split, selected: fix, first: rows[0]?.id });
  const open = named ?? (first ? rows[0] : undefined);
  const lost = !!fix && !named && !harnessChange && !!proposals.data && !!harnesses.data;
  const known = !!proposals.data;
  usePlaceFact(known ? `${count3(waiting)} waiting` : null);

  const list = (
    <>
      <ChecksHead overline={known ? `Fixes // ${count3(waiting)} waiting` : "Fixes"} title="Fixes" count={known ? waiting : undefined} />
      {known && fixes.length > 0 && (
        <AppFrameInset>
          <div className="flex flex-wrap items-center gap-2 pb-6">
            <FilterChipGroup label="Show" value={chip} onValueChange={(v) => setChip(v === "applied" || v === "closed" ? v : "waiting")}>
              {(["waiting", "applied", "closed"] as const).map((c) => (
                <FilterChip key={c} value={c} count={count(c)}>{CHIP_WORD[c]}</FilterChip>
              ))}
            </FilterChipGroup>
          </div>
        </AppFrameInset>
      )}
      <div className="flex flex-col gap-8 pb-8">
        <ListRead
          name="Fixes"
          loadingLabel="Reading the fixes"
          read={proposals}
          empty={rows.length === 0}
          emptyWords={
            fixes.length === 0 || chip === "waiting"
              ? { overline: "Fixes // 000", title: "No fixes to review.", body: "When a check has a fix, it shows here as a change to approve or reject." }
              : { overline: `${CHIP_WORD[chip]} // 000`, title: chip === "applied" ? "No fixes applied." : "No closed fixes." }
          }
          failedTitle="Couldn't read the fixes"
        >
          <ul aria-label="Fixes" className="flex flex-col">
            {rows.map((p) => (
              <FixRow key={p.id} p={p} loop={loop.get(p.id)} selected={frame.split && open?.id === p.id} onOpen={() => select(p.id)} />
            ))}
          </ul>
        </ListRead>
      </div>
    </>
  );

  const detail = open ? (
    <ProposalReview key={open.id} proposal={open} all={all} kind="fix" as="column" onOpen={(id) => select(id)} />
  ) : (
    <AppFrameInset>{lost ? <Gone onBack={() => select(undefined)} /> : <NothingChosen section="Fixes" thing="a fix" />}</AppFrameInset>
  );

  return <ListDetail label="Fixes" thing="a fix" open={!!named || lost} onBack={() => select(undefined)} list={list} detail={detail} />;
}
