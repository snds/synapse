// The graph, a view of Knowledge: `/graph` with the node open. `view=list` is the same nodes as
// a list, `flat` shows the 3D view flattened to the 2D map, and `height=recency` lifts by how
// lately a node changed instead of by its tier.
import { flag, layers, oneOf, str, type Layers, type Raw } from "../../shared/search-params.ts";

export const PATH = "/graph";

export type Search = { node?: string; view?: "list"; flat?: true; height?: "recency" } & Layers;

export const validateSearch = (s: Raw): Search => ({
  node: str(s.node),
  view: oneOf(s.view, ["list"] as const),
  flat: flag(s.flat),
  height: oneOf(s.height, ["recency"] as const),
  ...layers(s),
});
