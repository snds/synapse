import { createHashHistory, createRootRoute, createRoute, createRouter, lazyRouteComponent } from "@tanstack/react-router";
import { HealthView } from "@/components/HealthView";
import { HomeView } from "@/components/HomeView";
import { AgentAppsView } from "@/components/AgentAppsView";
import { PlaceView } from "@/components/PlaceView";
import { SettingsView } from "@/components/SettingsView";
import { ProjectsView } from "@/components/ProjectsView";
import { SkillsView } from "@/components/SkillsView";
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
export type HealthSearch = { issue?: string; severity?: Severity; tab?: "issues" | "fixes"; fix?: string };
const health = createRoute({
  getParentRoute: () => root,
  path: "/health",
  validateSearch: (s: Record<string, unknown>): HealthSearch => ({
    issue: typeof s.issue === "string" ? s.issue : undefined,
    severity: typeof s.severity === "string" && SEVERITIES.has(s.severity) ? (s.severity as Severity) : undefined,
    tab: s.tab === "fixes" ? "fixes" : undefined,
    fix: typeof s.fix === "string" ? s.fix : undefined,
  }),
  component: HealthView,
});

const str = (v: unknown) => (typeof v === "string" ? v : undefined);

const projects = createRoute({
  getParentRoute: () => root,
  path: "/projects",
  validateSearch: (s: Record<string, unknown>): { project?: string } => ({ project: str(s.project) }),
  component: ProjectsView,
});

const skills = createRoute({
  getParentRoute: () => root,
  path: "/skills",
  validateSearch: (s: Record<string, unknown>): { skill?: string; q?: string } => ({ skill: str(s.skill), q: str(s.q) }),
  component: SkillsView,
});

const apps = createRoute({
  getParentRoute: () => root,
  path: "/apps",
  validateSearch: (s: Record<string, unknown>): { app?: string } => ({ app: str(s.app) }),
  component: AgentAppsView,
});

const library = createRoute({
  getParentRoute: () => root,
  path: "/library",
  validateSearch: (s: Record<string, unknown>): { file?: string } => ({ file: str(s.file) }),
  // The editor (CodeMirror) loads when the Library first opens, not with the app.
  component: lazyRouteComponent(() => import("@/components/LibraryView"), "LibraryView"),
});

const graph = createRoute({
  getParentRoute: () => root,
  path: "/graph",
  validateSearch: (s: Record<string, unknown>): { node?: string; view?: "list" } => ({
    node: str(s.node),
    view: s.view === "list" ? "list" : undefined,
  }),
  // Sigma and its WebGL programs load when the graph first opens.
  component: lazyRouteComponent(() => import("@/components/GraphView"), "GraphView"),
});

const settings = createRoute({ getParentRoute: () => root, path: "/settings", component: SettingsView });

/** The places that aren't built yet. */
const place = createRoute({ getParentRoute: () => root, path: "/$place", component: PlaceView });

export const router = createRouter({ routeTree: root.addChildren([home, health, library, graph, projects, skills, apps, settings, place]), history: createHashHistory() });

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}
