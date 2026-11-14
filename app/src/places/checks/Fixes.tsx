// Checks' Fixes view: every proposal, waiting ones first, then what was applied, undone, rejected
// or replaced. The list and the review stand in the list + detail frame; the review's own content
// is today's (the change as a diff, then Accept or Reject) until the one review pattern is built
// (the briefs' Y-09).
import { useQuery } from "@tanstack/react-query";
import { AppFrameInset, EmptyState, ListRow, Skeleton, TruncatedText, useAppFrame } from "@unicron/ui";
import { ProposalDetails } from "@/components/Inspector";
import { proposalsQuery, type SavedProposal } from "@/lib/engine";
import { Gone, ListDetail, choosesFirst, useAddressSelection } from "@/shared/list-detail";
import { ChecksHead } from "./ChecksView";
import { two } from "./model";

const ORDER: Record<SavedProposal["state"], number> = { proposed: 0, applied: 1, undone: 2, dismissed: 3, superseded: 4 };
const STATE: Record<SavedProposal["state"], string> = { proposed: "Waiting", applied: "Applied", undone: "Undone", dismissed: "Rejected", superseded: "Replaced" };

export function FixesView({ fix }: { fix?: string }) {
  const frame = useAppFrame();
  const proposals = useQuery(proposalsQuery);
  const [, select] = useAddressSelection("fix");
  const list = [...(proposals.data ?? [])].sort((a, b) => ORDER[a.state] - ORDER[b.state] || b.id.localeCompare(a.id));
  const waiting = list.filter((p) => p.state === "proposed").length;
  const named = list.find((p) => p.id === fix);
  // Waiting fixes come first, so beside the detail the first one opens by itself (4.0).
  const first = choosesFirst({ needsFirst: list[0]?.state === "proposed", split: frame.split, selected: fix, first: list[0]?.id });
  const open = named ?? (first ? list[0] : undefined);
  const lost = !!fix && !named && !!proposals.data;

  return (
    <ListDetail
      label="Fixes"
      thing="a fix"
      open={!!named || lost}
      onBack={() => select(undefined)}
      list={
        <>
          <ChecksHead overline={`Fixes // ${two(waiting)} waiting`} title="Fixes" count={proposals.data ? list.length : undefined} />
          {proposals.isPending ? (
            <AppFrameInset>
              <div className="flex flex-col gap-5" aria-busy aria-label="Reading the fixes">
                <Skeleton variant="row" />
                <Skeleton variant="row" />
                <Skeleton variant="row" />
              </div>
            </AppFrameInset>
          ) : proposals.isError && !proposals.data ? (
            <AppFrameInset>
              <EmptyState tone="critical" overline="Fixes" title="Couldn't read the fixes." body={String(proposals.error)} actionLabel="Try again" onAction={() => void proposals.refetch()} />
            </AppFrameInset>
          ) : list.length === 0 ? (
            <AppFrameInset>
              <EmptyState overline="Fixes // 00" title="No fixes to review." body="When a check has a fix, it shows here as a change to approve or reject." />
            </AppFrameInset>
          ) : (
            <ul aria-label="Fixes" className="flex flex-col pb-8">
              {list.map((p) => (
                <ListRow
                  key={p.id}
                  render={<li />}
                  title={<TruncatedText lines={2}>{p.title}</TruncatedText>}
                  meta={p.files.join(", ")}
                  metaStyle="plain"
                  status={STATE[p.state]}
                  selected={frame.split && open?.id === p.id}
                  onClick={() => select(p.id)}
                />
              ))}
            </ul>
          )}
        </>
      }
      detail={
        lost ? (
          <AppFrameInset>
            <Gone onBack={() => select(undefined)} />
          </AppFrameInset>
        ) : (
          <ProposalDetails key={open?.id} proposal={open} onClose={() => select(undefined)} />
        )
      }
    />
  );
}
