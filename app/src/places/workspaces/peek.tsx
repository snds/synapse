// Workspaces' kind of peek (the briefs' Y-03): an import's finding, as its sheet shows it today:
// where, the quoted evidence, the proposed fix, and your decision. Its id is the import's id, a
// colon, then the finding's.
import { useQuery } from "@tanstack/react-query";
import { FindingSheet } from "@/components/ImportView";
import { importFindingsQuery } from "@/lib/engine";
import { definePeeks, PeekPending, usePeekFrame } from "@/shared/peek";

/** `imp-1:f-imp-1-0003` as the import and the finding. An import's id holds no colon. */
export function parseFinding(id: string): { importId: string; finding: string } {
  const at = id.indexOf(":");
  return at < 0 ? { importId: id, finding: "" } : { importId: id.slice(0, at), finding: id.slice(at + 1) };
}

function FindingPeek({ id }: { id: string }) {
  const { importId, finding } = parseFinding(id);
  const findings = useQuery(importFindingsQuery(importId));
  const peek = usePeekFrame();
  if (findings.isPending) return <PeekPending />;
  const chosen = findings.data?.findings.find((f) => f.id === finding);
  return <FindingSheet importId={importId} finding={chosen} decision={chosen ? findings.data?.review[chosen.id] : undefined} onClose={() => peek?.close()} />;
}

export default definePeeks([
  {
    kind: "finding",
    label: "Finding",
    section: "Imports",
    to: (id) => {
      const { importId, finding } = parseFinding(id);
      return { to: "/import", search: { id: importId, finding } };
    },
    Body: FindingPeek,
  },
]);
