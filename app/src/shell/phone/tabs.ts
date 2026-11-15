// The phone's sections (the briefs' Y-02): which tab an address belongs to, and what kind of
// screen it is, so the chrome draws the right rows. Plain functions, no React, so `npm test`
// runs them directly; Chrome.tsx draws them.
import type { IconName } from "@unicron/ui";

export type Tab = "overview" | "skills" | "knowledge" | "harnesses";

/** The four drawn tabs, in the bar's order, each with its root address. */
export const TABS: { id: Tab; label: string; icon: IconName; root: string }[] = [
  { id: "overview", label: "Overview", icon: "dashboard", root: "/" },
  { id: "skills", label: "Skills", icon: "skill-level", root: "/skills" },
  { id: "knowledge", label: "Knowledge", icon: "book", root: "/library" },
  { id: "harnesses", label: "Harnesses", icon: "flow", root: "/harnesses" },
];

/**
 * What a screen is on a phone:
 * - `root`: a tab's own screen. The lockup and Settings at the top; search, the tab bar and
 *   create at the bottom; its page head switches workspace.
 * - `hub`: a section the Overview pushes (Projects, History). A back button at the top;
 *   the tab bar stays, with Overview active, so a second tap on it goes back to the Overview.
 * - `search`: the bottom row kept, the search button current and no tab active.
 * - `pushed`: everything else, Checks among them (Mobile / 03 draws it with a back button and no
 *   tab bar), and any screen with a peek over it (Y-03: on a phone a peek is a pushed screen).
 *   A back button at the top; the bottom row holds only the screen's own actions.
 */
export type PhoneScreen = { kind: "root" | "hub" | "search" | "pushed"; tab: Tab | null; back: string };

const HUB = new Set(["/projects", "/history"]);
/** Where a pushed screen's back button goes when the app was opened on it (no screen behind it). */
const PARENT: Record<string, string> = {
  "/skill": "/skills", "/graph": "/library", "/personas": "/settings", "/agents": "/settings", "/merge": "/import",
};

/** What of an address's parameters changes the screen's kind: a peek, and Checks' open item. */
export type ScreenParams = { peek?: unknown; check?: unknown; issue?: unknown; fix?: unknown; run?: unknown; tab?: unknown; proposal?: unknown; skill?: unknown; file?: unknown; harness?: unknown; override?: unknown; project?: unknown };

/** The item a list opens, by the parameter that names it: open, it is a pushed screen (Mobile / 06, 09, 11; History's records, Y-22; a project, Y-17). */
const OPENS: Record<string, (keyof ScreenParams)[]> = { "/skills": ["skill"], "/library": ["file"], "/harnesses": ["harness", "run"], "/history": ["override", "run"], "/projects": ["project"] };

/**
 * The screen at an address. An address with no place is a pushed screen of no tab.
 * `search` is the address's parameters: a peek makes any place a pushed screen whose way back is
 * the place itself, and an open item of Checks goes back to Checks' list.
 */
export function phoneScreen(path: string, search: ScreenParams = {}): PhoneScreen {
  if (typeof search.peek === "string" && search.peek) return { kind: "pushed", tab: null, back: path };
  if (path === "/health") {
    const open = [search.check, search.issue, search.fix, search.run].some((v) => typeof v === "string" && v);
    return { kind: "pushed", tab: null, back: open ? "/health" : "/" };
  }
  // Harnesses' Review is a pushed screen, as Mobile / 02 draws it: back, no tab bar (Y-09).
  if (path === "/harnesses" && search.tab === "review") return { kind: "pushed", tab: null, back: "/harnesses" };
  if ((OPENS[path] ?? []).some((k) => typeof search[k] === "string" && search[k])) return { kind: "pushed", tab: null, back: path };
  const root = TABS.find((t) => t.root === path);
  if (root) return { kind: "root", tab: root.id, back: root.root };
  if (path === "/search") return { kind: "search", tab: null, back: "/" };
  if (HUB.has(path)) return { kind: "hub", tab: "overview", back: "/" };
  const known = ["/skill", "/graph", "/personas", "/agents", "/settings", "/import", "/merge", "/create", "/welcome"].includes(path);
  // An address with no place is no tab's: nothing shows active (contract §3), and back goes to the Overview (Y-35).
  if (!known) return { kind: "pushed", tab: null, back: "/" };
  return { kind: "pushed", tab: null, back: PARENT[path] ?? "/" };
}

/** The tab bar's own create, where a section has one: Skills, once creating a skill is real. */
export function ownCreate(tab: Tab | null, canCreateSkill: boolean): "skill" | null {
  return tab === "skills" && canCreateSkill ? "skill" : null;
}

/** One row of quick create. */
export type CreateRow = { id: "skill" | "import" | "workspace"; label: string; icon: IconName; href?: string };

/**
 * Quick create's rows (Y-02): only what works. "New skill" joins on the day it is real; "New
 * check" and "New persona" are drawn and have no call behind them, so they are left out.
 */
export function createRows(canCreateSkill: boolean): CreateRow[] {
  const rows: CreateRow[] = [];
  if (canCreateSkill) rows.push({ id: "skill", label: "New skill", icon: "skill-level" });
  rows.push({ id: "import", label: "Import a folder", icon: "folder", href: "#/import?new=1" });
  rows.push({ id: "workspace", label: "New workspace", icon: "add", href: "#/create" });
  return rows;
}

/** The workspace a sideways swipe on the page head steps to, or null when there is no other. */
export function stepWorkspace<W extends { open: boolean }>(all: W[], direction: "previous" | "next"): W | null {
  const at = all.findIndex((w) => w.open);
  if (at < 0 || all.length < 2) return null;
  return all[(at + (direction === "next" ? 1 : -1) + all.length) % all.length];
}

/** A count as mono text writes one: two digits, three from 100, a comma from 1,000. */
const two = (n: number): string => (n < 100 ? String(n).padStart(2, "0") : n.toLocaleString("en-US"));

/**
 * A tab root's overline, as each frame draws it, with real values (Y-02). The drawn "+3 this
 * week" and "+12 today" have no data, so they are left out; a count not read yet is left out
 * with its separator. The overline role sets the capitals.
 */
export function tabOverline(tab: Tab, facts: { workspace?: string; skills?: number; files?: number; harnesses?: number; proposed?: number }): string {
  const join = (...parts: (string | false | undefined)[]) => parts.filter(Boolean).join(" // ");
  switch (tab) {
    case "overview": return join(facts.workspace, "Overview");
    case "skills": return join("Skills", facts.skills !== undefined && two(facts.skills));
    case "knowledge": return join("Knowledge", facts.files !== undefined && `${two(facts.files)} notes`);
    case "harnesses": return join("Harnesses", facts.harnesses !== undefined && two(facts.harnesses), !!facts.proposed && `${two(facts.proposed)} proposed`);
  }
}

/**
 * The screens behind the one on show, oldest first, as this page has seen them: what a pushed
 * screen's back button returns to. An address that is the one just before the last is a step
 * back; any other is a step on. The app's links are plain addresses as often as router calls, so
 * the router's own count of steps can't be relied on; this one sees every change of address.
 */
export function nextTrail(trail: string[], href: string): string[] {
  if (trail[trail.length - 1] === href) return trail;
  if (trail.length > 1 && trail[trail.length - 2] === href) return trail.slice(0, -1);
  return [...trail, href];
}
