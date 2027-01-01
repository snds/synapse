// Ask (tray design G9, approved 2026-11-28): Synapse keeps no chats. "Ask about this" hands the
// question to a chat app. With Warpcore on this computer, one button opens a new Warpcore chat in
// the project, the item quoted. Without it, Claude Code starts in the workspace with the question,
// or the question is copied for any other agent. Nothing is sent on its own: the question waits.
import type { ChatScope } from "@/lib/chat";
import type { OverlapRecord } from "@/lib/combine";

/** What an Ask is about: the item a screen shows (or the whole workspace) and, when there is one, the question. */
export type AskSubject = { scope: ChatScope; question?: string };

/** The question in plain words: what was asked, then the item it's about. */
export function askText({ scope, question }: AskSubject): string {
  const about = scope.item ? `About ${scope.title}, at ${scope.item} in my workspace.` : "About my workspace.";
  const asked = (question ?? scope.prompt ?? "").trim();
  return asked ? `${asked}\n\n${about}` : about;
}

/**
 * The project an item sits in, as a workspace-relative folder: the folder under a `projects` area
 * (`07-projects/26-synapse/SESSION-STATE.md` → `07-projects/26-synapse`). Warpcore files the new
 * chat in the project whose context folder, folder or name matches; no match is no project.
 */
export function askProject(item: string | null | undefined): string | null {
  if (!item) return null;
  const parts = item.split("/");
  const area = parts.findIndex((p) => /(^|-)projects$/i.test(p));
  return area >= 0 && parts[area + 1] ? parts.slice(0, area + 2).join("/") : null;
}

/**
 * The address that opens a new Warpcore chat with the question waiting in its box. `base` is a
 * server's web address, or `warpcore://open` when Warpcore runs only on this computer: the system
 * hands that link to its app.
 */
export function warpcoreAskUrl(base: string, subject: AskSubject, from: string): string {
  const q = new URLSearchParams({ q: askText(subject), from });
  const project = askProject(subject.scope.item);
  if (project) q.set("project", project);
  return `${base.replace(/\/+$/, "")}/ask?${q.toString()}`;
}

/** The longest address the service opens (`resume.rs`, `open_url`). */
export const LINK_MAX = 2048;

/** Whether an address is the link to Warpcore's app. The system refuses it once the app is gone. */
export const isAppLink = (url: string) => url.startsWith("warpcore://");

/** A draft to ask Warpcore for (D298). `seen` is what Synapse noticed that the draft should work from. */
export type DraftAsk = { make: "note" | "skill"; about: string; seen?: string };

/** The address that opens a new Warpcore chat with the request for a draft waiting in its box. */
export function warpcoreDraftUrl(base: string, { make, about, seen }: DraftAsk, from: string): string {
  const url = (q: string) => `${base.replace(/\/+$/, "")}/ask?${new URLSearchParams({ make, about: about.trim(), from, ...(q && { q }) }).toString()}`;
  let q = seen?.trim() ?? "";
  // What was seen is cut to fit, so a long list of steps still opens.
  while (q && url(q).length > LINK_MAX) q = `${q.slice(0, -40).trimEnd()}…`.replace(/^…$/, "");
  return url(q);
}

/** The most skills Warpcore combines at once. It would leave out the rest without saying so. */
const COMBINE_MAX = 4;

/**
 * The skills to name in a combine link (D298), or null when Warpcore can't take the overlap. It
 * finds each one by its folder's name in the workspace's repo, so every item has to be a skill of
 * this workspace with a folder name of its own.
 */
export function warpcoreSkills(o: OverlapRecord): string[] | null {
  if (o.kind !== "duplicate" || o.state !== "open") return null;
  if (o.members.some(({ item }) => item.kind !== "skill" || item.source !== "workspace")) return null;
  const names = o.members.map(({ item }) => item.path.replace(/\/SKILL\.md$/, "").split("/").pop() ?? "");
  const fits = names.every((n) => /^[\w.-]{1,80}$/.test(n)) && new Set(names).size === names.length;
  return fits && names.length >= 2 && names.length <= COMBINE_MAX ? names : null;
}

/** The address that opens a new Warpcore chat asking for these skills as one. The first keeps its name. */
export function warpcoreCombineUrl(base: string, skills: string[], from: string): string {
  return `${base.replace(/\/+$/, "")}/ask?${new URLSearchParams({ make: "combine", skills: skills.join(","), from }).toString()}`;
}
