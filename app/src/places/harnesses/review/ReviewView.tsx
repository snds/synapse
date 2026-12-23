// Harnesses › Review (the drawn Desktop / 02 `43:1066` and Mobile / 02 `42:232`; the briefs' Y-09):
// the harness changes agents proposed, beside the one review pattern. `/harnesses?tab=review` with
// `proposal=<id>`: an address state of Harnesses, not a view in its views row (the needs-you block,
// a run's "Proposals filed" and the Overview reach it).
//
// The list: the changes that wait (`PROPOSED // nn`, "Review"), the first chosen beside the detail;
// then the decided ones, so an applied change can still be undone. On a phone the list is the
// screen and a change is pushed over it, as drawn.
import { useQuery } from "@tanstack/react-query";
import { AppFrameInset, SectionHeader, TruncatedText, useAppFrame } from "@unicron/ui";
import { proposalsQuery, type SavedProposal } from "@/lib/engine";
import { ago } from "@/lib/resume";
import { Gone, ListDetail, NothingChosen, choosesFirst, useAddressSelection, useCopyItemLink } from "@/shared/list-detail";
import { ListRead } from "@/shared/list-states";
import { PlaceHead } from "@/shared/PlaceHead";
import { harnessesQuery } from "@/shared/queries";
import { ProposalReview, STATUS_WORD, asState, byHarness, byReviewOrder, harnessChangesOf, reviewAddress, rowMeta, count3, useFiledBy } from "@/shared/review";
import { RowWithActions } from "@/shared/row-actions";
import { usePlaceFact } from "@/shell/Shell";
import { ClockTime, metaLine } from "@/shared/ClockTime";

/** One harness change: its title, `{n} FILES // {ago}` (and who filed it), its state's word. Tap or swipe right to open. */
function ChangeRow({ p, selected, onOpen }: { p: SavedProposal; selected: boolean; onOpen: () => void }) {
  const by = useFiledBy(p.id);
  const copy = useCopyItemLink({ ...reviewAddress("harness", p.id), webPath: p.files[0] });
  return (
    <RowWithActions
      title={<TruncatedText lines={2}>{p.title}</TruncatedText>}
      meta={metaLine(rowMeta({ files: p.files.length }), <ClockTime at={p.created} />, by)}
      status={STATUS_WORD[asState(p.state)]}
      selected={selected}
      onClick={onOpen}
      actions={{ leading: { label: "Open", icon: "document", run: onOpen, reversible: true }, menu: [{ label: "Copy link", icon: "link", run: copy }] }}
    />
  );
}

export function ReviewView({ proposal }: { proposal?: string }) {
  const frame = useAppFrame();
  const proposals = useQuery(proposalsQuery);
  const harnesses = useQuery(harnessesQuery);
  const [, select] = useAddressSelection("proposal");
  const all = proposals.data ?? [];
  const changes = byReviewOrder(harnessChangesOf(all, harnesses.data?.proposals));
  const waiting = changes.filter((p) => asState(p.state) === "proposed");
  const decided = changes.filter((p) => asState(p.state) !== "proposed");
  const named = changes.find((p) => p.id === proposal);
  // What waits comes first, so beside the detail the first change opens by itself (4.0).
  const groups = byHarness(waiting);
  const top = groups[0]?.changes[0];
  const first = choosesFirst({ needsFirst: !!top, split: frame.split, selected: proposal, first: top?.id });
  const open = named ?? (first ? top : undefined);
  const known = !!proposals.data && !!harnesses.data;
  const lost = !!proposal && !named && known;
  // The status line's end: when the open change was proposed (drawn: PROPOSED 2 H AGO).
  usePlaceFact(open ? `Proposed · ${ago(open.created)}` : null);

  const read = {
    isPending: proposals.isPending || harnesses.isPending,
    isError: proposals.isError || harnesses.isError,
    error: proposals.error ?? harnesses.error,
    data: known ? changes : undefined,
    refetch: () => Promise.all([proposals.refetch(), harnesses.refetch()]),
  };
  const row = (p: SavedProposal) => <ChangeRow key={p.id} p={p} selected={frame.split && open?.id === p.id} onOpen={() => select(p.id)} />;

  const list = (
    <>
      <PlaceHead overline={known ? `Proposed · ${count3(waiting.length)}` : "Proposed"} title="Review" count={known ? waiting.length : undefined} waiting={!frame.split} own={{ harnessChanges: true }} />
      <div className="flex flex-col gap-8 pb-8">
        <ListRead
          name="Review"
          loadingLabel="Reading the harness changes"
          read={read}
          empty={changes.length === 0}
          emptyWords={{ overline: "Proposed · 0", title: "No harness changes to review.", body: "When an agent proposes a change to a harness, it shows here to approve or reject." }}
          failedTitle="Couldn't read the harness changes"
        >
          {/* By harness, as the notification that opens this says it. Changes to one harness are drafted from the same file, so they are a choice. */}
          {groups.map(({ harness, changes: list }) => (
            <section key={harness} aria-label={harness} className="flex flex-col gap-3">
              <AppFrameInset>
                <SectionHeader title={harness} count={list.length} />
                {list.length > 1 && <p className="type-caption text-text-secondary">These change the same file, so approve one at most.</p>}
              </AppFrameInset>
              <ul aria-label={`Changes to ${harness}`} className="flex flex-col">{list.map(row)}</ul>
            </section>
          ))}
          {waiting.length === 0 && (
            <AppFrameInset>
              <p className="type-body text-text-secondary">Nothing waits for review.</p>
            </AppFrameInset>
          )}
          {decided.length > 0 && (
            <section className="flex flex-col gap-3">
              <AppFrameInset>
                <SectionHeader title="Decided" count={decided.length} />
              </AppFrameInset>
              <ul aria-label="Decided harness changes" className="flex flex-col">{decided.map(row)}</ul>
            </section>
          )}
        </ListRead>
      </div>
    </>
  );

  const detail = open ? (
    <ProposalReview key={open.id} proposal={open} all={all} kind="harness" as="column" onOpen={(id) => select(id)} />
  ) : (
    <AppFrameInset>{lost ? <Gone onBack={() => select(undefined)} /> : <NothingChosen section="Review" thing="a harness change" />}</AppFrameInset>
  );

  return <ListDetail label="Review" section="Review" thing="a harness change" open={!!named || lost} onBack={() => select(undefined)} list={list} detail={detail} />;
}
