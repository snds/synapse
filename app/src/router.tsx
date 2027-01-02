import { createHashHistory, createRootRoute, createRoute, createRouter, redirect, type SearchSchemaInput } from "@tanstack/react-router";
import { Shell } from "@/components/Shell";
import * as agents from "@/places/agents";
import * as asks from "@/places/asks";
import * as checks from "@/places/checks";
import * as coordination from "@/places/coordination";
import * as devices from "@/places/devices";
import * as draft from "@/places/draft";
import * as graph from "@/places/graph";
import * as harnesses from "@/places/harnesses";
import * as history from "@/places/history";
import * as knowledge from "@/places/knowledge";
import * as overview from "@/places/overview";
import * as projects from "@/places/projects";
import * as search from "@/places/search";
import * as settings from "@/places/settings";
import * as skills from "@/places/skills";
import * as sources from "@/places/sources";
import * as welcome from "@/places/welcome";
import * as start from "@/places/start";
import * as workspaces from "@/places/workspaces";
import * as workspace from "@/places/workspace";
import type { Moved } from "@/shared/search-params";

// Each place has an address, and what's selected is part of it, so a reload or a link lands on
// the same view. Hash addresses (#/health) work the same in the app and in a plain browser, with
// no server rules for deep links.
//
// This file only wires the places together. A place's path, its parameters and its view are its
// own: `places/<place>/route.ts` (which `npm test` checks without a browser) and `index.ts`.
// Where a link may say more than the place reads (an older name for a view, a name to come),
// the place's `LinkSearch` is what links are checked against.

export type { Search as HealthSearch } from "@/places/checks";
export type { ImportSearch } from "@/places/workspaces";

const root = createRootRoute({ component: Shell });

/** Sends an address that moved to where it lives now, with the parameters it carries. */
const go = (m: Moved) => redirect({ to: m.to as never, search: m.search as never, replace: true });

const routes = [
  createRoute({ getParentRoute: () => root, path: overview.PATH, validateSearch: overview.validateSearch, component: overview.View }),
  createRoute({ getParentRoute: () => root, path: asks.PATH, validateSearch: asks.validateSearch, component: asks.View }),
  createRoute({
    getParentRoute: () => root,
    path: checks.PATH,
    validateSearch: (s: checks.LinkSearch & SearchSchemaInput) => checks.validateSearch(s),
    component: checks.View,
  }),
  createRoute({
    getParentRoute: () => root,
    path: harnesses.PATH,
    validateSearch: (s: harnesses.LinkSearch & SearchSchemaInput) => harnesses.validateSearch(s),
    component: harnesses.View,
  }),
  createRoute({ getParentRoute: () => root, path: history.PATH, validateSearch: history.validateSearch, component: history.View }),
  createRoute({ getParentRoute: () => root, path: knowledge.PATH, validateSearch: knowledge.validateSearch, component: knowledge.View }),
  createRoute({ getParentRoute: () => root, path: graph.PATH, validateSearch: graph.validateSearch, component: graph.View }),
  createRoute({ getParentRoute: () => root, path: projects.PATH, validateSearch: projects.validateSearch, component: projects.View }),
  createRoute({ getParentRoute: () => root, path: skills.PATH, validateSearch: skills.validateSearch, component: skills.View }),
  createRoute({ getParentRoute: () => root, path: skills.PAGE_PATH, validateSearch: skills.validatePageSearch, component: skills.PageView }),
  createRoute({
    getParentRoute: () => root,
    path: settings.PERSONAS_PATH,
    beforeLoad: () => {
      throw go(settings.personasMoved());
    },
  }),
  createRoute({ getParentRoute: () => root, path: agents.PATH, validateSearch: agents.validateSearch, component: agents.View }),
  createRoute({
    getParentRoute: () => root,
    path: agents.OLD_PATH,
    beforeLoad: ({ location }) => {
      throw go(agents.moved(location.search));
    },
  }),
  createRoute({ getParentRoute: () => root, path: search.PATH, validateSearch: search.validateSearch, component: search.View }),
  createRoute({
    getParentRoute: () => root,
    path: settings.PATH,
    validateSearch: (s: settings.LinkSearch & SearchSchemaInput) => settings.validateSearch(s),
    beforeLoad: ({ location }) => {
      const moved = settings.moved(location.search);
      if (moved) throw go(moved);
    },
    component: settings.View,
  }),
  createRoute({ getParentRoute: () => root, path: workspaces.IMPORT_PATH, validateSearch: workspaces.validateImportSearch, component: workspaces.ImportView }),
  createRoute({ getParentRoute: () => root, path: workspaces.HOLDING_PATH, validateSearch: workspaces.validateHoldingSearch, component: workspaces.HoldingView }),
  createRoute({ getParentRoute: () => root, path: workspaces.MERGE_PATH, validateSearch: workspaces.validateMergeSearch, component: workspaces.MergeView }),
  // "New workspace" is the interview's start (Sean, 2026-11-20): the old wizard's address moves there.
  createRoute({ getParentRoute: () => root, path: workspaces.CREATE_PATH, beforeLoad: () => go({ to: start.PATH, search: {} }) }),
  createRoute({ getParentRoute: () => root, path: welcome.PATH, validateSearch: welcome.validateSearch, component: welcome.View }),
  createRoute({ getParentRoute: () => root, path: start.PATH, validateSearch: start.validateSearch, component: start.View }),
  createRoute({ getParentRoute: () => root, path: coordination.PATH, validateSearch: coordination.validateSearch, component: coordination.View }),
  createRoute({ getParentRoute: () => root, path: devices.PATH, validateSearch: devices.validateSearch, component: devices.View }),
  createRoute({ getParentRoute: () => root, path: draft.PATH, validateSearch: draft.validateSearch, component: draft.View }),
  createRoute({ getParentRoute: () => root, path: sources.PATH, validateSearch: sources.validateSearch, component: sources.View }),
  createRoute({ getParentRoute: () => root, path: welcome.NOWHERE_PATH, component: welcome.NowhereView }),
  createRoute({ getParentRoute: () => root, path: workspace.PATH, validateSearch: workspace.validateSearch, component: workspace.View }),
];

export const router = createRouter({ routeTree: root.addChildren(routes), history: createHashHistory() });

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}
