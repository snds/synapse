// The needs-you block in words (the briefs' Y-04): what its title, its one sentence and its two
// actions say for the first thing that waits, and what the place on screen already lists, so the
// block never shows a thing twice. Plain functions over shared/needs-you.ts, so `npm test` runs
// them directly; NeedsYouSlot.tsx draws them.
import type { Need, Own, TimedNeed } from "../shared/needs-you.ts";
import { appName, until } from "../places/coordination/words.ts";
import { count3 } from "./status.ts";

/** Where an action goes: an address, or the Ask first layer. */
export type Go = { to: string; search?: Record<string, string> } | { ask: true };

export type BlockWords = {
  /** `Awaiting your review // 02 fixes`: the overline role sets the capitals. */
  title: string;
  /** For an agent's call: the moment it is refused, on this page's clock. The title then ends with the time left. */
  deadline?: number;
  body: string;
  /** The one solid action. */
  action: { label: string; go: Go };
  /** The text action. */
  secondary?: { label: string; go: Go };
};

const plural = (n: number, one: string, many: string) => (n === 1 ? one : many);
/** A project as a person names it: its folder, from the path of its SESSION-STATE.md. */
const projectName = (path: string) => path.split("/").filter(Boolean).slice(-2, -1)[0] ?? path;

/** A file as a person names it: no folders. */
export const fileName = (path: string) => path.split("/").pop() || path;

/** Where a paused write is decided: its collision on Coordination. */
export const pauseGo = (p: { session: string; path: string }): Go => ({ to: "/coordination", search: { view: "collision", session: p.session, path: p.path } });

/** The block's words for the first thing that waits. `service` names a service as a person reads it. */
export function blockWords(need: Need, service: (id: string) => string = (id) => id): BlockWords {
  switch (need.kind) {
    case "call":
      return {
        title: "Agent asks",
        deadline: need.call.deadline,
        body: `${need.call.tool} on ${service(need.call.service)}, as ${need.call.identity}`,
        action: { label: "Answer", go: { ask: true } },
      };
    case "pause": {
      const end = until(need.pause.held_s);
      return {
        title: `Paused ${plural(need.count, "write", "writes")} · ${count3(need.count)}`,
        body: `${appName(need.pause.surface)} can't save ${fileName(need.pause.path)}. ${appName(need.pause.holder_surface)} has it${end ? ` until ${end}` : ""}.`,
        action: { label: "Choose", go: pauseGo(need.pause) },
      };
    }
    case "proposals": {
      const noun = need.harnessChanges === 0 ? plural(need.fixes, "fix", "fixes")
        : need.fixes === 0 ? plural(need.harnessChanges, "harness change", "harness changes")
        : "changes";
      return {
        title: `Awaiting your review · ${count3(need.count)} ${noun}`,
        body: need.titles.join(" · "),
        action: {
          label: "Review",
          go: need.first.harness
            ? { to: "/harnesses", search: { tab: "review", proposal: need.first.id } }
            : { to: "/health", search: { tab: "fixes", fix: need.first.id } },
        },
        secondary: { label: "See all", go: need.all === "harnesses" ? { to: "/harnesses", search: { tab: "review" } } : { to: "/health", search: { tab: "fixes" } } },
      };
    }
    case "setup":
      return {
        title: `Setup changes · ${count3(need.count)}`,
        body: "An agent asked for these. Nothing changes until you approve exactly what will change.",
        action: { label: "Review", go: { to: "/settings", search: { section: "workspace", details: "upkeep" } } },
      };
    case "runs": {
      const project = need.run.project;
      return {
        title: `Runs to decide · ${count3(need.count)}`,
        body: project ? `${need.run.task} · ${projectName(project)}` : need.run.task,
        action: { label: "Decide", go: { to: "/harnesses", search: { run: need.run.run } } },
        secondary: { label: "See all", go: project ? { to: "/projects", search: { project } } : { to: "/harnesses", search: { tab: "runs" } } },
      };
    }
  }
}

/** What runs out, as a row of the Overview: what is asked, who waits, and the button that answers. */
export type TimedWords = { title: string; line: string; deadline?: number; button: string; go: Go };

export function timedWords(need: TimedNeed, service: (id: string) => string = (id) => id): TimedWords {
  if (need.kind === "call") {
    const tool = need.call.tool.replace(/[_-]+/g, " ").trim();
    return { title: `${tool[0]?.toUpperCase() ?? ""}${tool.slice(1)} in ${service(need.call.service)}`, line: `An agent asks, as ${need.call.identity}.`, deadline: need.call.deadline, button: "Answer", go: { ask: true } };
  }
  const end = until(need.pause.held_s);
  return {
    title: `${appName(need.pause.surface)} can't save ${fileName(need.pause.path)}`,
    line: `${appName(need.pause.holder_surface)} has it${end ? ` until ${end}` : ""}.`,
    button: "Choose", go: pauseGo(need.pause),
  };
}

/**
 * What the place at an address lists by itself (Y-04): Fixes lists the fixes that wait, the
 * Harnesses list its proposed changes, Upkeep's details the setup changes, and a run's own detail
 * that run. The block leaves those out there and shows the next kind, or nothing.
 */
export function ownAt(path: string, search: Record<string, unknown> = {}): Own {
  const str = (v: unknown) => (typeof v === "string" && v ? v : undefined);
  const own: Own = {};
  // The Overview lists all that can wait, and Agents ask what agents ask of it.
  if (path === "/" || path === "/asks") Object.assign(own, { fixes: true, harnessChanges: true, setup: true, runs: true });
  if (path === "/coordination") own.pauses = true;
  if (path === "/health" && search.tab === "fixes") own.fixes = true;
  if (path === "/harnesses") {
    if (search.tab === undefined || search.tab === "harnesses" || search.tab === "review") own.harnessChanges = true;
    if (str(search.run)) own.run = str(search.run);
  }
  if (path === "/settings" && (search.section === "upkeep" || search.details === "upkeep")) own.setup = true;
  return own;
}
