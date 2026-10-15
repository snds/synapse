import { createHashHistory, createRootRoute, createRoute, createRouter } from "@tanstack/react-router";
import { HealthView } from "@/components/HealthView";
import { HomeView } from "@/components/HomeView";
import { PlaceView } from "@/components/PlaceView";
import { Shell } from "@/components/Shell";
import type { Severity } from "@/mock/data";

// Each place has an address, and what's selected is part of it, so a reload or a link lands on
// the same view. Hash addresses (#/health) work the same in the app and in a plain browser, with
// no server rules for deep links.

const root = createRootRoute({ component: Shell });

export type HomeSearch = { project?: string };
const home = createRoute({
  getParentRoute: () => root,
  path: "/",
  validateSearch: (s: Record<string, unknown>): HomeSearch => ({ project: typeof s.project === "string" ? s.project : undefined }),
  component: HomeView,
});

const SEVERITIES = new Set(["critical", "high", "medium", "low", "info"]);
export type HealthSearch = { issue?: string; severity?: Severity };
const health = createRoute({
  getParentRoute: () => root,
  path: "/health",
  validateSearch: (s: Record<string, unknown>): HealthSearch => ({
    issue: typeof s.issue === "string" ? s.issue : undefined,
    severity: typeof s.severity === "string" && SEVERITIES.has(s.severity) ? (s.severity as Severity) : undefined,
  }),
  component: HealthView,
});

/** The places that aren't built yet, and Settings. */
const place = createRoute({ getParentRoute: () => root, path: "/$place", component: PlaceView });

export const router = createRouter({ routeTree: root.addChildren([home, health, place]), history: createHashHistory() });

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}
