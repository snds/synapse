/**
 * What can be done about each issue (Sean's UI review round 2, F20–F22). Health and Home don't
 * list problems for you to work out; they group them by remedy, each with its action:
 *
 * - **automatic:** a mechanical fix the engine drafts by itself (`draft_fixes`).
 * - **agent:** an edit an agent can draft on your OK, checked before and after (`agent_fix`).
 * - **decision:** a move, or an edit no agent is asked to make: yours to decide, with the fix named.
 * - **migration:** a model v1 rule the migration fixes everywhere at once (D88).
 * - **upkeep:** how the workspace works inside (a baton's size, a layout rule, a tool manifest):
 *   Synapse resolves it for the workspace and keeps a quiet log (D193). Not counted on Home or the
 *   sidebar.
 *
 * A file already in a waiting proposal is **waiting** instead: there's a draft to review. One the
 * person left for now is **left** until the day they picked (Sean's design decision 2, 2027-01-01).
 */
import type { Issue } from "@/generated/Issue";
import { plainLine, plainMore, plainTitle, type About } from "./check-words.ts";
import { plain } from "./rich.ts";

export type Remedy = "waiting" | "automatic" | "agent" | "decision" | "migration" | "upkeep" | "left";

export const REMEDY_ORDER: Remedy[] = ["waiting", "automatic", "agent", "decision", "migration", "upkeep", "left"];

/**
 * Each remedy in words (the briefs' Y-07): its group's heading, what happens when you act on it,
 * and its tone, which Home still uses for its band. `automatic` is headed by the app's own name
 * where a screen has it (`remedyTitle`); the words here stand without it.
 */
export const REMEDY: Record<Remedy, { title: string; does: string; icon: "test-tool" | "tools" | "bot" | "user" | "hourglass" | "tool-kit"; tone: Tone }> = {
  waiting: { title: "Ready to review", does: "A fix for these is ready. Review the change, then approve or reject it.", icon: "test-tool", tone: "brand" },
  automatic: { title: "The app can fix", does: "Mechanical fixes, drafted as one change for you to review.", icon: "tools", tone: "success" },
  agent: { title: "An agent can fix", does: "Edits an agent makes on your OK, checked before and after. Fix them all at once, or draft one kind to review each change.", icon: "bot", tone: "info" },
  decision: { title: "Needs your decision", does: "Choices only you can make. Pick one, or hand it to an agent; Synapse checks what comes back.", icon: "user", tone: "warning" },
  migration: { title: "Waits on the migration", does: "The model migration fixes these everywhere at once (D88). Nothing to do one by one.", icon: "hourglass", tone: "muted" },
  upkeep: { title: "Upkeep", does: "How the workspace works inside. Synapse looks after these; nothing for you to do.", icon: "tool-kit", tone: "muted" },
  left: { title: "Left for later", does: "You left these until a date you picked.", icon: "hourglass", tone: "muted" },
};

/** A remedy's heading with the app's name in it: "{app} can fix" for the fixes the app makes itself (Y-07; the name is brand.json's, D37). */
export const remedyTitle = (remedy: Remedy, app: string): string => (remedy === "automatic" ? `${app} can fix` : REMEDY[remedy].title);

/** What a fix with an agent covers: all of them, some checks, or some files. */
export type Scope = { checks?: string[]; paths?: string[] };

/**
 * A bulk fix: across more than one kind of fix, such as every fix an agent can draft. It's made,
 * checked, committed and merged with no review of each change (Sean's app feedback, 2026-10-28);
 * one file or one kind of fix is drafted for review instead. So a group that spans two or more
 * checks offers "Fix {n}", and one check, or any set of files, "Draft {n}".
 */
export const isBulk = (scope: Scope) => !scope.paths?.length && (scope.checks === undefined || scope.checks.length > 1);

/** A remedy's tint: the extension layer's status surfaces, and neutral for the migration. */
export type Tone = "brand" | "success" | "info" | "warning" | "muted";

/**
 * A fix's heading in the dialog, for the checks an agent drafts most. What the fix changes comes
 * from the engine, a plain sentence per check (`sy_check::change`).
 */
export const CHECK_CHANGE: Record<string, { what: (n: number) => string }> = {
  "skills.description-length": { what: (n) => `Shorten ${counted(n, "skill description")}` },
  "structure.schema": { what: (n) => `Fix the frontmatter in ${counted(n, "file")}` },
};

/** The overview's remedy hints: older services send none. */
export type Hints = { automatic?: string[]; not_for_agents?: Record<string, string>; upkeep?: Record<string, string>; left?: Record<string, string> };

/** The day an issue left for later comes back (`YYYY-MM-DD`), when it was left. */
export const leftUntil = (i: Issue, hints: Hints): string | undefined => ("id" in i ? hints.left?.[String(i.id)] : undefined);

/** What the files and issues around a remedy are: the files a proposal waits on, and the issues an
 * agent estimate left out (by `blindKey`), each with why. */
export type Context = { waiting?: Set<string>; blind?: Map<string, string> };

/** An issue left out of an agent run, as the estimate names it: its file and its check. */
export const blindKey = (path: string, check: string) => `${path}\n${check}`;

/** Why no agent is asked to draft an issue's fix, when none is. */
export function whyNotAgent(i: Issue, hints: Hints, ctx: Context = {}): string | undefined {
  const notFor = hints.not_for_agents?.[i.check];
  if (notFor) return notFor;
  return i.nodes.map((n) => ctx.blind?.get(blindKey(n, i.check))).find(Boolean);
}

/** An issue's remedy. */
export function remedyOf(i: Issue, hints: Hints, ctx: Context = {}): Remedy {
  if (i.summary.startsWith("Migration pending")) return "migration";
  if (i.check in (hints.upkeep ?? {})) return "upkeep";
  if (leftUntil(i, hints)) return "left";
  if (i.nodes.length > 0 && i.nodes.every((n) => ctx.waiting?.has(n))) return "waiting";
  if (i.fix_kind === "mechanical" && (hints.automatic ?? []).includes(i.check)) return "automatic";
  const blind = i.nodes.length > 0 && i.nodes.every((n) => ctx.blind?.has(blindKey(n, i.check)));
  if (i.fix_kind === "edit" && !(i.check in (hints.not_for_agents ?? {})) && !blind) return "agent";
  return "decision";
}

/** Issues that share a check, as one group: the check, its issues, and the files they cover. */
export type CheckGroup<T extends Issue> = { check: string; issues: T[]; files: number; worst: Issue["severity"] };

const RANK: Record<Issue["severity"], number> = { critical: 0, high: 1, medium: 2, low: 3, info: 4 };

/** Issues by remedy, in REMEDY_ORDER, each remedy's issues grouped by check, worst first. */
export function byRemedy<T extends Issue>(issues: T[], hints: Hints, ctx: Context = {}): { remedy: Remedy; groups: CheckGroup<T>[]; count: number }[] {
  const out = new Map<Remedy, Map<string, T[]>>();
  for (const i of issues) {
    const r = remedyOf(i, hints, ctx);
    const checks = out.get(r) ?? new Map<string, T[]>();
    checks.set(i.check, [...(checks.get(i.check) ?? []), i]);
    out.set(r, checks);
  }
  return REMEDY_ORDER.filter((r) => out.has(r)).map((remedy) => {
    const groups = [...out.get(remedy)!.entries()].map(([check, list]) => ({
      check,
      issues: list,
      files: list.reduce((n, i) => n + i.count, 0),
      worst: list.reduce<Issue["severity"]>((w, i) => (RANK[i.severity] < RANK[w] ? i.severity : w), "info"),
    }));
    groups.sort((a, b) => RANK[a.worst] - RANK[b.worst] || b.files - a.files);
    return { remedy, groups, count: groups.reduce((n, g) => n + g.issues.length, 0) };
  });
}

/** The issues that are yours now: everything but upkeep (D193) and what you left for later, for Home's counts and the sidebar's badge. */
export function forYou<T extends Issue>(issues: T[], hints: Hints): T[] {
  return issues.filter((i) => !(i.check in (hints.upkeep ?? {})) && !leftUntil(i, hints));
}

/**
 * What kind of file frontmatter sits in, when a group's files are all one kind: "Skill frontmatter
 * has incorrect formatting" (Sean, 2026-12-30). The check reads every note, so a mixed group names none.
 */
function frontmatterTitle(paths: string[]): string {
  const all = (kind: RegExp) => paths.length > 0 && paths.every((p) => kind.test(p));
  const whose = all(/(^|\/)SKILL\.md$/i) ? "Skill frontmatter" : all(/^(\d+-)?projects\//i) ? "Project frontmatter" : "Frontmatter";
  return `${whose} has incorrect formatting`;
}

/** A group's heading: the check in words, or its one issue's summary. */
export function groupTitle(g: CheckGroup<Issue>): string {
  // An editor's changes are named by the editor, when there's one.
  if (g.check === "editors.changed" && g.issues.length === 1) return g.issues[0].summary.split(";")[0];
  if (g.check === "frontmatter.portable") return frontmatterTitle(g.issues.flatMap((i) => i.nodes));
  return plainTitle(g.check, aboutOf(g)) ?? (g.issues.length === 1 ? plain(g.issues[0].summary) : sentence(g.check));
}

const aboutOf = (g: CheckGroup<Issue>): About => ({ n: g.issues.length || g.files, files: g.files, summary: plain(g.issues[0]?.summary ?? "") });

/** A check with no words of its own, as words: `tokens.budget` is "Tokens budget". */
const sentence = (check: string) => {
  const words = check.replace(/[._-]+/g, " ").trim();
  return words ? words[0].toUpperCase() + words.slice(1) : check;
};

/** The one line under a group's title: what the check means, else the first issue's own words when the title isn't them. */
export function groupLine(g: CheckGroup<Issue>, more = false): string | undefined {
  if (g.check === "frontmatter.portable") return g.issues.length === 1 && /version/i.test(g.issues[0].summary) ? "Without quotes, some apps misread the version." : "Without quotes, some apps misread the values.";
  const words = (more ? plainMore : plainLine)(g.check, aboutOf(g));
  if (words) return words;
  const own = plain(g.issues[0]?.summary ?? "");
  return own && own !== groupTitle(g) ? own : undefined;
}

/** A count with its noun: `1 file`, `52 files`. */
export const counted = (n: number, one: string, many = `${one}s`) => `${n.toLocaleString()} ${n === 1 ? one : many}`;

/** One kind of fix in a run: the check, its files, and what the change is. */
export type Planned = { check: string; files: string[]; what: string; change: string };

/** A run's asks as kinds of fix, largest first, each in words. */
export function planOf(e: { asks: { path: string; issues: { check: string; fix: string; change?: string }[] }[] }): Planned[] {
  const byCheck = new Map<string, { files: string[]; change: string }>();
  for (const a of e.asks)
    for (const i of a.issues) {
      // The engine's plain sentence; an older service sends only the fix, in the agent's words.
      const g = byCheck.get(i.check) ?? { files: [], change: i.change || plain(i.fix) };
      if (!g.files.includes(a.path)) g.files.push(a.path);
      byCheck.set(i.check, g);
    }
  return [...byCheck.entries()]
    .map(([check, g]) => {
      const known = CHECK_CHANGE[check];
      return {
        check,
        files: g.files,
        what: known ? known.what(g.files.length) : `${check === "frontmatter.portable" ? frontmatterTitle(g.files) : groupTitle({ check, issues: [], files: g.files.length, worst: "info" })} (${counted(g.files.length, "file")})`,
        change: g.change,
      };
    })
    .sort((a, b) => b.files.length - a.files.length);
}

/** A file's short name: its folder for a skill (`03-skills/tidy/SKILL.md` is `tidy`), else its name. */
export const shortName = (path: string) => {
  const parts = path.split("/");
  const file = parts.at(-1) ?? path;
  return file === "SKILL.md" && parts.length > 1 ? parts.at(-2)! : file.replace(/\.md$/, "");
};
