import { createHashHistory, createRootRoute, createRoute, createRouter, lazyRouteComponent, redirect } from "@tanstack/react-router";
import { HarnessesView } from "@/components/HarnessesView";
import { HistoryView } from "@/components/HistoryView";
import { HealthView } from "@/components/HealthView";
import { HomeView } from "@/components/HomeView";
import { ImportView } from "@/components/ImportView";
import { MergeView } from "@/components/MergeView";
import { CreateView } from "@/components/CreateView";
import type { ReviewFilter } from "@/lib/imports";
import { PlaceView } from "@/components/PlaceView";
import { SettingsView } from "@/components/SettingsView";
import { settingsSection, type SettingsSection } from "@/lib/settings";
import { ProjectsView } from "@/components/ProjectsView";
import { SkillsView } from "@/components/SkillsView";
import { Shell } from "@/components/Shell";
import type { Severity } from "@/mock/data";

// Each place has an address, and what's selected is part of it, so a reload or a link lands on
// the same view. Hash addresses (#/health) work the same in the app and in a plain browser, with
// no server rules for deep links.

const root = createRootRoute({ component: Shell });

// Home has no selection: a project opens in Projects (F1).
const home = createRoute({ getParentRoute: () => root, path: "/", component: HomeView });

const SEVERITIES = new Set(["critical", "high", "medium", "low", "info"]);
// `remedy` opens one remedy's issues as a sheet: the sheet Home opens in place (f-open-in-place).
export type HealthSearch = { issue?: string; severity?: Severity; tab?: "issues" | "fixes" | "tools" | "scores"; fix?: string; run?: string; remedy?: "decision"; from?: "decision" };
const health = createRoute({
  getParentRoute: () => root,
  path: "/health",
  validateSearch: (s: Record<string, unknown>): HealthSearch => ({
    issue: typeof s.issue === "string" ? s.issue : undefined,
    severity: typeof s.severity === "string" && SEVERITIES.has(s.severity) ? (s.severity as Severity) : undefined,
    tab: s.tab === "fixes" || s.tab === "tools" || s.tab === "scores" ? s.tab : undefined,
    fix: typeof s.fix === "string" ? s.fix : undefined,
    run: typeof s.run === "string" ? s.run : undefined,
    remedy: s.remedy === "decision" ? "decision" : undefined,
    // An issue picked from the decisions sheet goes back to it (f-issue-back).
    from: s.from === "decision" ? "decision" : undefined,
  }),
  component: HealthView,
});

const str = (v: unknown) => (typeof v === "string" ? v : undefined);

const projects = createRoute({
  getParentRoute: () => root,
  path: "/projects",
  // `resume` opens the Resume dialog for the project (the palette's ⌘↵), then clears itself.
  validateSearch: (s: Record<string, unknown>): { project?: string; resume?: boolean; item?: string } => ({
    project: str(s.project),
    resume: s.resume === true || s.resume === "true" || s.resume === 1 ? true : undefined,
    // A baton field (`next-action`) or a status-page item (`test-c8`), for a link to land on (D107).
    item: str(s.item),
  }),
  component: ProjectsView,
});

const skills = createRoute({
  getParentRoute: () => root,
  path: "/skills",
  validateSearch: (s: Record<string, unknown>): { skill?: string } => ({ skill: str(s.skill) }),
  component: SkillsView,
});

// Agent apps moved into Settings (F4); an old address still lands there.
const apps = createRoute({
  getParentRoute: () => root,
  path: "/apps",
  validateSearch: (s: Record<string, unknown>): { app?: string } => ({ app: str(s.app) }),
  beforeLoad: ({ search }) => {
    throw redirect({ to: "/settings", search: { section: "apps", app: search.app } });
  },
});

const library = createRoute({
  getParentRoute: () => root,
  path: "/library",
  validateSearch: (s: Record<string, unknown>): { file?: string; item?: string } => ({ file: str(s.file), item: str(s.item) }),
  // The editor (CodeMirror) loads when the Library first opens, not with the app.
  component: lazyRouteComponent(() => import("@/components/LibraryView"), "LibraryView"),
});

const graph = createRoute({
  getParentRoute: () => root,
  path: "/graph",
  // `flat` shows the 3D view flattened to the 2D map; `height` lifts by recency instead of tier.
  validateSearch: (s: Record<string, unknown>): { node?: string; view?: "list"; flat?: boolean; height?: "recency" } => ({
    node: str(s.node),
    view: s.view === "list" ? "list" : undefined,
    flat: s.flat === true || s.flat === "true" || s.flat === 1 ? true : undefined,
    height: s.height === "recency" ? "recency" : undefined,
  }),
  // three.js loads when the graph first opens.
  component: lazyRouteComponent(() => import("@/components/GraphView"), "GraphView"),
});

/** Harnesses (Stage H item 14): the harness or run open in the sheet. */
const harnesses = createRoute({
  getParentRoute: () => root,
  path: "/harnesses",
  validateSearch: (s: Record<string, unknown>): { harness?: string; run?: string; tab?: "runs" | "checks" | "gates" } => ({
    harness: str(s.harness),
    run: str(s.run),
    tab: s.tab === "runs" || s.tab === "checks" || s.tab === "gates" ? s.tab : undefined,
  }),
  component: HarnessesView,
});

/** History: Sean's gate overrides (the workspace's signed ledger) and this device's receipts. */
const history = createRoute({
  getParentRoute: () => root,
  path: "/history",
  validateSearch: (s: Record<string, unknown>): { override?: string } => ({ override: str(s.override) }),
  component: HistoryView,
});

const settings = createRoute({
  getParentRoute: () => root,
  path: "/settings",
  validateSearch: (s: Record<string, unknown>): { section?: SettingsSection; app?: string; tab?: string } => ({
    // An older section's name (general, setup) still lands on the one that replaced it.
    section: settingsSection(s.section),
    app: str(s.app),
    // A section's own tab, such as Identities, Rules or Activity in Identities & access.
    tab: str(s.tab),
  }),
  component: SettingsView,
});

/** Import as a new workspace (Stage 3 item 6): which import, and the finding open in the sheet. */
const FILTERS = new Set(["waiting", "accept", "edit", "reject"]);
export type ImportSearch = { id?: string; finding?: string; filter?: ReviewFilter };
const importPlace = createRoute({
  getParentRoute: () => root,
  path: "/import",
  validateSearch: (s: Record<string, unknown>): ImportSearch => ({
    id: str(s.id),
    finding: str(s.finding),
    filter: typeof s.filter === "string" && FILTERS.has(s.filter) ? (s.filter as ReviewFilter) : undefined,
  }),
  component: ImportView,
});

/** Create a workspace (Stage 3 item 9). */
const createPlace = createRoute({ getParentRoute: () => root, path: "/create", component: CreateView });

/** Import into this workspace (Stage 3 item 11, D99). */
const mergePlace = createRoute({ getParentRoute: () => root, path: "/merge", component: MergeView });

/** The places that aren't built yet. */
const place = createRoute({ getParentRoute: () => root, path: "/$place", component: PlaceView });

/** A skill's page (item 8): its document beside its contract. CodeMirror loads with it, as with the Library. */
const skillPage = createRoute({
  getParentRoute: () => root,
  path: "/skill",
  validateSearch: (s: Record<string, unknown>): { path?: string } => ({ path: str(s.path) }),
  component: lazyRouteComponent(() => import("@/components/SkillPage"), "SkillPage"),
});

export const router = createRouter({ routeTree: root.addChildren([home, health, harnesses, history, library, graph, projects, skills, skillPage, apps, settings, importPlace, mergePlace, createPlace, place]), history: createHashHistory() });

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}
