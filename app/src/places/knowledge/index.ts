// Knowledge: the view its address shows. Today that is the Library.
import { lazyRouteComponent } from "@tanstack/react-router";

export * from "./route";
/** The editor (CodeMirror) loads when the Library first opens, not with the app. */
export const View = lazyRouteComponent(() => import("@/components/LibraryView"), "LibraryView");
