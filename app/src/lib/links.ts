/**
 * Links to items (D107). Every item the app shows has a link that opens it: in the app, through
 * the `sy-app://` scheme (`sy-app://health?issue=…`); on a phone, the same item on the web (the
 * file on GitHub at its anchor or line). `sy://` is the secret-reference scheme (D37), never this.
 *
 * Links only show. A link carries only the parameters a place reads to show something; the ones
 * that start something, such as Projects' `resume` (it opens the Resume dialog), are dropped.
 */

import type { WebBase } from "@/generated/WebBase";

export const SCHEME = "sy-app:";

/** Each place a link can open, and the parameters it may carry there: what to show, never what to do. */
const SHOWS: Record<string, string[]> = {
  home: [],
  library: ["file", "item"],
  graph: ["node", "view", "flat", "height"],
  skills: ["skill", "q"],
  skill: ["path"],
  health: ["check", "issue", "show", "severity", "tab", "fix", "run", "digest", "correction"],
  projects: ["project", "item"],
  // A harness, one of its runs, or a change to one under review (`tab=review&proposal=…`).
  harnesses: ["tab", "harness", "run", "proposal", "show"],
  // Agent apps and personas are places now; the two older forms still open (the router sends them on).
  agents: ["app"],
  personas: ["persona"],
  apps: ["app"],
  settings: ["section", "app", "tab", "details"],
  search: ["q", "kind"],
  import: ["id", "finding", "filter"],
  merge: [],
  create: [],
  // The Sources place (L2.9): the listener's notification opens `sources?tab=listener`.
  sources: ["tab", "source", "overlap", "entry", "show", "kind", "inbox"],
};

export type Target = { to: string; search: Record<string, string | boolean> };

/** Where an app link goes, or null for one this app doesn't open (another scheme, an unknown place). */
export function parseAppLink(raw: string): Target | null {
  let u: URL;
  try {
    u = new URL(raw.trim());
  } catch {
    return null;
  }
  if (u.protocol !== SCHEME) return null;
  // `sy-app://health?…`: the place is the host. `sy-app:health?…` reads the same.
  const place = (u.hostname || u.pathname.replace(/^\/+/, "").split("/")[0] || "home").toLowerCase();
  const allowed = SHOWS[place];
  if (!allowed) return null;
  const search: Record<string, string | boolean> = {};
  for (const [k, v] of u.searchParams) {
    if (allowed.includes(k) && v !== "") search[k] = v === "true" ? true : v;
  }
  return { to: place === "home" ? "/" : `/${place}`, search };
}

/** The app link to what's on screen: the place and the parameters that say which item. */
export function appLink(pathname: string, search: Record<string, unknown>): string {
  const place = pathname.replace(/^\/+/, "").split("/")[0] || "home";
  const q = new URLSearchParams();
  for (const k of SHOWS[place] ?? []) {
    const v = search[k];
    if (v !== undefined && v !== null && v !== "" && v !== false) q.set(k, String(v));
  }
  const qs = q.toString();
  return `sy-app://${place}${qs ? `?${qs}` : ""}`;
}

/**
 * A file on the web (D107's phone form): on GitHub, at a heading's anchor on the default branch, or
 * at a line pinned to the branch's commit so the line can't move (Linked references).
 */
export function webLink(base: WebBase | null | undefined, path: string, at?: { anchor?: string; line?: number }): string | undefined {
  if (!base || !path) return undefined;
  const file = path.split("/").map(encodeURIComponent).join("/");
  // A line needs the file's text, not its rendering: GitHub numbers lines only with ?plain=1.
  if (at?.line) return `${base.blob}${base.commit ?? base.branch}/${file}?plain=1#L${at.line}`;
  return `${base.blob}${base.branch}/${file}${at?.anchor ? `#${at.anchor}` : ""}`;
}

/** What Copy link copies: both forms, each on its own labelled line, so either can be tapped. */
export function linkText(app: string, web?: string): string {
  return web ? `In the app: ${app}\nOn the web: ${web}` : `In the app: ${app}`;
}

/** A heading's anchor as GitHub writes it: lower case, punctuation gone, spaces to hyphens. */
export function slug(heading: string): string {
  return heading
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\s_-]/gu, "")
    .replace(/\s/g, "-");
}

/**
 * Where an item's anchor is in a file's text: an explicit anchor (`<a name="d107"></a>`, an
 * `id="…"`) or a heading whose anchor it is. -1 when the file has no such item.
 */
export function anchorOffset(text: string, item: string): number {
  const id = item.toLowerCase();
  const explicit = new RegExp(`(?:name|id)="${id.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}"`);
  const m = explicit.exec(text);
  if (m) return text.lastIndexOf("\n", m.index) + 1;
  let at = 0;
  for (const line of text.split("\n")) {
    const h = /^#{1,6}\s+(.*?)\s*#*\s*$/.exec(line);
    if (h && slug(h[1]) === id) return at;
    at += line.length + 1;
  }
  return -1;
}

/** A baton field's id in a link (`next-action`) and its key in the baton's fields (`next_action`). */
export const fieldKey = (item: string) => item.replaceAll("-", "_");
export const fieldItem = (key: string) => key.replaceAll("_", "-");

/** A baton label as a field's key, the service's rule (sy-check `label_key`): `Next action` is `next_action`. */
export function labelKey(label: string): string {
  const l = label.trim().toLowerCase();
  if (l === "tl;dr (for future agent)" || l === "tl;dr") return "tldr";
  if (l === "in-flight / do-not-touch") return "in_flight";
  return l.replace(/[^a-z0-9]+/g, "_").replace(/^_+|_+$/g, "");
}

/** The line a baton field starts on (`- **Next action**:`), counted from 1, for its web link. */
export function fieldLine(text: string, key: string): number | undefined {
  const n = text.split("\n").findIndex((l) => {
    const m = /^\s*[-*]\s+\*\*([^*]+)\*\*/.exec(l);
    return !!m && labelKey(m[1]) === key;
  });
  return n < 0 ? undefined : n + 1;
}
