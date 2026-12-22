// A node's health on the graph: what the checks found in it, and for a file nothing links to, the
// clean-up scan's word on it. Each row is the way to its fix, in Checks.
import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { ListRow } from "@unicron/ui";
import { SheetSection } from "@/components/DetailSheet";
import type { GraphNode } from "@/generated/GraphNode";
import { fileQuery } from "@/lib/engine";
import { shortName } from "@/lib/remedy";
import { cleanupQuery } from "@/places/checks/cleanup/queries";
import { nodeCleanup } from "./health";

export function NodeHealth({ node, linked, reached }: { node: GraphNode; /** It has a link, either way. */ linked: boolean; /** Something links to it. */ reached: boolean }) {
  const file = useQuery({ ...fileQuery(node.path), enabled: node.issues > 0 });
  // The scan reads the whole workspace, so only a file nothing links to asks for it.
  const scan = useQuery({ ...cleanupQuery, enabled: !reached });
  const issues = file.data?.issues ?? [];
  const cleanup = reached ? undefined : nodeCleanup(scan.data?.scan, node.path);
  if (node.issues === 0 && linked && !cleanup) return null;
  return (
    <SheetSection title="Health" defaultOpen>
      <div className="flex flex-col">
        {issues.map((i) => (
          <ListRow key={`${i.check}:${i.summary}`} render={<Link to="/health" search={{ check: i.check }} />} title={i.summary} meta={i.fix} />
        ))}
        {/* The graph counted some that the file's own answer leaves out, such as a grouped one. */}
        {node.issues > 0 && !file.isPending && issues.length === 0 && <ListRow render={<Link to="/health" />} title="Open Checks" meta={shortName(node.path)} />}
        {cleanup ? (
          <ListRow render={<Link to="/health" search={{ tab: "cleanup", group: cleanup.group }} />} title={cleanup.title} meta={cleanup.fix} />
        ) : (
          !linked && <ListRow render={<Link to="/library" search={{ file: node.path }} />} title="No links" meta="Add one to a related file" />
        )}
      </div>
    </SheetSection>
  );
}
