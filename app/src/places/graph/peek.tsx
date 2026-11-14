// The graph's kind of peek (the briefs' Y-03): a node, as its sheet shows it today: what it is,
// then every edge in words, each a way to move along it.
import { useQuery } from "@tanstack/react-query";
import { graphQuery, NodeDetails } from "@/components/GraphView";
import { definePeeks, PeekPending, useOpenPeek, usePeekFrame } from "@/shared/peek";

function NodePeek({ id: path }: { id: string }) {
  const graph = useQuery(graphQuery);
  const peek = usePeekFrame();
  const open = useOpenPeek();
  const data = graph.data;
  if (!data) return <PeekPending />;
  const node = data.nodes.find((n) => n.path === path);
  // The same order of types the graph colours by.
  const types = [...new Set(data.nodes.map((n) => n.node_type ?? "unknown"))].sort();
  return (
    <NodeDetails
      node={node}
      data={data}
      typeIndex={types.indexOf(node?.node_type ?? "unknown")}
      // Moving along an edge opens the next node as a peek, with the way back to this one.
      onSelect={(next) => (next ? open("node", next) : peek?.close())}
      onClose={() => peek?.close()}
    />
  );
}

export default definePeeks([{ kind: "node", label: "Node", section: "Graph", to: (id) => ({ to: "/graph", search: { node: id } }), Body: NodePeek }]);
