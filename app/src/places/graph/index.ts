// The graph: the view its address shows.
import { lazyRouteComponent } from "@tanstack/react-router";

export * from "./route";
/** three.js loads when the graph first opens. */
export const View = lazyRouteComponent(() => import("@/components/GraphView"), "GraphView");
