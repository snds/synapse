// Harnesses' kinds of peek (the briefs' Y-03): a harness change waiting for review, and a run.
// The change is the review pattern (shared/review); a run shows what its sheet shows today.
import { useQuery } from "@tanstack/react-query";
import { RunSheet } from "@/components/HarnessesView";
import { ProposalReview } from "@/shared/review";
import { proposalsQuery } from "@/lib/engine";
import { definePeeks, PeekPending, usePeekFrame } from "@/shared/peek";
import { harnessesQuery } from "@/shared/queries";

/** A harness change, in the one review pattern (Y-09): why, the change, then Approve or Reject. */
function ProposalPeek({ id }: { id: string }) {
  const proposals = useQuery(proposalsQuery);
  if (!proposals.data) return <PeekPending />;
  const p = proposals.data.find((x) => x.id === id);
  if (!p) return <PeekPending gone />;
  return <ProposalReview proposal={p} all={proposals.data} kind="harness" as="peek" />;
}

/** A run: each criterion's result, and your call where the gate waits for one. */
function RunPeek({ id }: { id: string }) {
  const harnesses = useQuery(harnessesQuery);
  const peek = usePeekFrame();
  const d = harnesses.data;
  if (!d) return <PeekPending />;
  const r = d.runs.find((x) => x.run === id);
  return <RunSheet r={r} h={d.harnesses.find((x) => x.id === r?.harness)} proposals={d.proposals} onClose={() => peek?.close()} />;
}

export default definePeeks([
  { kind: "proposal", label: "Harness change", section: "Harnesses", to: (id) => ({ to: "/harnesses", search: { tab: "review", proposal: id } }), Body: ProposalPeek },
  { kind: "run", label: "Run", section: "Harnesses", to: (id) => ({ to: "/harnesses", search: { tab: "runs", run: id } }), Body: RunPeek },
]);
