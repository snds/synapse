// The app's places, as the shell shows them (the briefs' Y-01 and 3.2): the sidebar's groups,
// which item is current at an address, and the status line's breadcrumb. Plain functions, no
// React and no engine call, so `npm test` runs them directly. The hooks that read the router are
// in go.ts; the sidebar itself is Sidebar.tsx.
import type { IconName } from "@unicron/ui";

/**
 * Every place an address can show. The ids are the ones the views have always passed to `Page`
 * (`home`, `health`, `library`), so no view changes; the names a person reads are the 2026-11
 * ones (Overview, Checks, Knowledge).
 */
export type Place =
  | "home" | "library" | "graph" | "skills" | "health" | "harnesses" | "projects" | "history" | "personas" | "agents"
  | "settings" | "search" | "welcome" | "create" | "import" | "merge" | "devices"
  | "sources"
  | "workspace"
  | "coordination";

export type PlaceItem = {
  id: Place;
  label: string;
  icon: IconName;
  /** A place that is a view of another (Graph, of Knowledge): it has no sidebar item, and keeps that one current. */
  under?: Place;
};

/**
 * The places by group, in the sidebar's order. The command menu lists every item; the sidebar
 * leaves out the ones `under` another, and draws Agents as one item per agent app found.
 */
export const PLACES: { group: string; items: PlaceItem[] }[] = [
  { group: "Workspace", items: [
    { id: "home", label: "Overview", icon: "dashboard" },
    // Sources (D247, L2.9): where skills, rules and tools come from.
    { id: "sources", label: "Sources", icon: "chart--relationship" },
    // The Workspace place (Stage L item L3.10, DESIGN-L §2 place 3): structure by kind, summaries, projects.
    { id: "workspace", label: "Workspace", icon: "folder" },
    { id: "skills", label: "Skills", icon: "skill-level" },
    { id: "library", label: "Knowledge", icon: "book" },
    { id: "graph", label: "Graph", icon: "chart--network", under: "library" },
    { id: "harnesses", label: "Harnesses", icon: "flow" },
    { id: "health", label: "Checks", icon: "checkmark--outline" },
    { id: "personas", label: "Personas", icon: "user--avatar" },
  ] },
  { group: "Work", items: [
    { id: "projects", label: "Projects", icon: "roadmap" },
    { id: "history", label: "History", icon: "recently-viewed" },
    // Coordination (Stage L item L5.19, D247; DESIGN-L §2 place 6): live sessions, claims, handoffs.
    { id: "coordination", label: "Coordination", icon: "partnership" },
    // Devices (Stage L item L5.19, DESIGN-L §2 place 7): devices, sync, the home server, pairing, the recovery kit.
    { id: "devices", label: "Devices", icon: "devices" },
  ] },
  { group: "Agents", items: [
    { id: "agents", label: "Agents", icon: "bot" },
  ] },
];

const LABELS: Partial<Record<Place, string>> = {
  settings: "Settings", search: "Search", welcome: "Welcome", create: "New workspace", import: "Imports", merge: "Import into this workspace",
};
const ITEMS = PLACES.flatMap((g) => g.items);
const ALL: Place[] = [...ITEMS.map((i) => i.id), "settings", "search", "welcome", "create", "import", "merge"];
export const isPlace = (s: string): s is Place => (ALL as string[]).includes(s);
export const placeLabel = (p: Place): string => ITEMS.find((i) => i.id === p)?.label ?? LABELS[p] ?? p;

/** Each place's address. Checks and Knowledge keep the addresses they had, so old links work. */
export const ADDRESS: Record<Place, string> = {
  home: "/", library: "/library", graph: "/graph", skills: "/skills", health: "/health", harnesses: "/harnesses",
  projects: "/projects", history: "/history", personas: "/personas", agents: "/agents", settings: "/settings",
  search: "/search", welcome: "/welcome", create: "/create", import: "/import", merge: "/merge",
  devices: "/devices",
  sources: "/sources",
  workspace: "/workspace",
  coordination: "/coordination",
};

/** The place an address belongs to; an address with no place reads as the Overview, as it always has. */
export function placeOf(path: string): Place {
  const name = path.replace(/^\//, "") || "home";
  // A skill's page (/skill) belongs to Skills.
  if (name === "skill") return "skills";
  // A draft gathered from local knowledge (/draft, L1.7) belongs to Knowledge.
  if (name === "draft") return "library";
  return isPlace(name) ? name : "home";
}

/** A link inside the app, as an address the hash router reads: `#/health?tab=fixes`. */
export function hrefTo(path: string, search: Record<string, string | undefined> = {}): string {
  const q = new URLSearchParams();
  for (const [k, v] of Object.entries(search)) if (v !== undefined) q.set(k, v);
  const s = q.toString();
  return `#${path}${s ? `?${s}` : ""}`;
}

/**
 * A label that is followed by a count. Unicron draws the two side by side with no space in the
 * text between them, so the item reads "Skills12" to anything that reads the page's text, while
 * its name is "Skills, 12". The space makes the text "Skills 12", which the name holds (WCAG 2.5.3,
 * label in name; `npm run a11y` checks it).
 */
export const spaced = (label: string) => `${label} `;

/**
 * The navigation item that is current at an address, or null when none is (Y-01, "Active state"):
 * a place's id; `agents:<app>` on one agent app; null on Imports, Import into this workspace, New
 * workspace, first run and an address with no place, which sit under no item. A view of a place
 * keeps that place: Graph keeps Knowledge, a skill's page keeps Skills, and Fixes and Tools are
 * addresses of Checks already.
 */
export function currentItem(path: string, search: { app?: unknown } = {}): string | null {
  const name = path.replace(/^\//, "");
  if (name === "") return "home";
  if (name === "skill") return "skills";
  if (name === "draft") return "library";
  if (!isPlace(name) || name === "home") return null;
  if (name === "import" || name === "merge" || name === "create" || name === "welcome") return null;
  if (name === "agents") return typeof search.app === "string" && search.app ? `agents:${search.app}` : "agents";
  return ITEMS.find((i) => i.id === name)?.under ?? name;
}

/** One step of the breadcrumb. Every step but the last carries the way back to it. */
export type Crumb = { label: string; href?: string };

const CHECKS_VIEWS: Record<string, string> = { fixes: "Fixes", tools: "Tools", scores: "Scorecards" };
/** The Checks view's chip, as the drawn breadcrumb names it (`CHECKS // FAILING`). */
const CHECKS_SHOWS: Record<string, string> = { "": "Failing", upkeep: "Upkeep", migration: "Migration" };
const WORKSPACE_VIEWS: Record<string, string> = { summaries: "Summaries", projects: "Projects" };
const HARNESS_VIEWS: Record<string, string> = { runs: "Runs", checkers: "Checkers", gates: "Gates", review: "Review" };

/** A skill's name from its document's path: the folder of a SKILL.md, else the file. */
function skillName(path: string): string {
  const parts = path.split("/").filter(Boolean);
  const file = parts.pop() ?? path;
  return /^SKILL\.md$/i.test(file) && parts.length ? parts[parts.length - 1] : file;
}

/**
 * The status line's breadcrumb (Y-01): the workspace, the place, then the view of it on show.
 * Search stands alone (cross-app decisions 6). `names` are the words only the app knows: the open
 * workspace's name, the Settings section on show, the agent app on show.
 */
export function crumbs(
  path: string,
  search: Record<string, unknown> = {},
  names: { workspace?: string; section?: string; agent?: string } = {},
): Crumb[] {
  const name = path.replace(/^\//, "");
  if (name === "search") return [{ label: "Search" }];
  if (name === "welcome") return [];
  const out: Crumb[] = [];
  if (names.workspace) out.push({ label: names.workspace, href: hrefTo("/") });
  const known = name === "" || name === "skill" || name === "draft" || (isPlace(name) && name !== "home");
  if (!known) return [...out, { label: "Not found" }];
  const place = placeOf(path);
  const item = ITEMS.find((i) => i.id === place);
  // A view of another place sits under it: Knowledge // Graph.
  if (item?.under) out.push({ label: placeLabel(item.under), href: hrefTo(ADDRESS[item.under]) });
  const here: Crumb = { label: placeLabel(place), href: hrefTo(ADDRESS[place]) };
  const str = (v: unknown) => (typeof v === "string" && v ? v : undefined);
  const view =
    name === "skill" ? str(search.path) && skillName(str(search.path)!)
    : name === "draft" ? "New draft"
    : place === "health" ? CHECKS_VIEWS[str(search.tab) ?? ""] ?? CHECKS_SHOWS[str(search.show) ?? ""]
    : place === "harnesses" ? HARNESS_VIEWS[str(search.tab) ?? ""]
    : place === "workspace" ? WORKSPACE_VIEWS[str(search.tab) ?? ""] ?? (str(search.item) && str(search.item)!.split("/").filter(Boolean).pop())
    : place === "settings" ? names.section
    : place === "agents" ? names.agent
    : undefined;
  out.push(here);
  if (view) out.push({ label: view });
  // The last step is where you are: it is never a link.
  delete out[out.length - 1].href;
  return out;
}
