// Harnesses' kinds of peek (the briefs' Y-03): a harness change waiting for review, and a run.
// Each shows what its sheet shows today.
import { useQuery } from "@tanstack/react-query";
import { RunSheet } from "@/components/HarnessesView";
import { ProposalDetails } from "@/components/Inspector";
import { proposalsQuery } from "@/lib/engine";
import { definePeeks, PeekPending, usePeekFrame } from "@/shared/peek";
import { harnessesQuery } from "@/shared/queries";

/** A harness change: the change as a diff, then its decision. */
function ProposalPeek({ id }: { id: string }) {
  const proposals = useQuery(proposalsQuery);
  const peek = usePeekFrame();
  return <ProposalDetails proposal={proposals.data?.find((p) => p.id === id)} onClose={() => peek?.close()} />;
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
