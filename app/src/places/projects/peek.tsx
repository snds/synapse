// Projects' kind of peek (the briefs' Y-03): the doc an ask points at, opened at its heading, as
// its sheet shows it today. Its id is the project's path, a space, then the reference as the ask
// writes it (`docs/plan.md#rollout`); a workspace path holds no space before its reference.
import { DocSheet } from "@/components/DocSheet";
import { definePeeks, usePeekFrame } from "@/shared/peek";

/** `07-projects/26-x docs/plan.md#rollout` as the project and the reference. */
export function parseDoc(id: string): { project: string; reference: string } {
  const at = id.indexOf(" ");
  return at < 0 ? { project: "", reference: id } : { project: id.slice(0, at), reference: id.slice(at + 1) };
}

function DocPeek({ id }: { id: string }) {
  const { project, reference } = parseDoc(id);
  const peek = usePeekFrame();
  return <DocSheet project={project} reference={reference} onClose={() => peek?.close()} />;
}

export default definePeeks([
  { kind: "doc", label: "Doc", section: "Projects", to: (id) => ({ to: "/projects", search: { project: parseDoc(id).project } }), Body: DocPeek },
]);
