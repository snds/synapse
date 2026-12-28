// The Sources place (Stage L item L2.9; SY-20 to SY-25): the words and the shaping its screens
// use, as plain functions so `npm test` checks them with no browser. The service's methods are
// `sources_*` (crates/sy-service/src/sources.rs); the shapes are the engine's own (ts-rs).
import type { IndexItem } from "../generated/IndexItem.ts";
import type { InboxChange } from "../generated/InboxChange.ts";
import type { InboxEntry } from "../generated/InboxEntry.ts";
import type { SourceDrift } from "../generated/SourceDrift.ts";
import type { SourceRow } from "../generated/SourceRow.ts";
import type { SourceSwitches } from "../generated/SourceSwitches.ts";
import type { Listing } from "../generated/Listing.ts";

export type { IndexItem, InboxEntry, InboxChange, SourceDrift, SourceRow, SourceSwitches, Listing };

/** Each kind of source, as a person reads it. */
const KIND_WORDS: Record<string, string> = {
  workspace: "Your workspace",
  "git-repo": "Git repo",
  "plugin-marketplace": "Plugin marketplace",
  "skill-index": "Skill index",
  "package-manifest": "Package manifest",
  "mcp-registry": "MCP registry",
};

export const kindWords = (kind: string): string => KIND_WORDS[kind] ?? kind;

/** An item kind, plural, as a count reads (`3 skills`). */
const ITEM_PLURAL: Record<string, string> = {
  skill: "skills", rule: "rules", harness: "harnesses", tool: "tools", knowledge: "notes", framework: "frameworks",
  reference: "references", plugin: "plugins", "mcp-server": "MCP servers", hook: "hooks", command: "commands", agent: "agents",
};

const ITEM_ONE: Record<string, string> = { "mcp-server": "MCP server", knowledge: "note" };

export function countWords(n: number, kind: string): string {
  return `${n.toLocaleString("en-US")} ${n === 1 ? (ITEM_ONE[kind] ?? kind) : (ITEM_PLURAL[kind] ?? `${kind}s`)}`;
}

export const isWorkspace = (r: SourceRow): boolean => r.source.kind === "workspace";

/** A source's name: your workspace says so; another source goes by its id. */
export function sourceName(r: SourceRow): string {
  return isWorkspace(r) ? `${r.source.id} · your workspace` : r.source.id;
}

/** SY-20's licence column: yours, the one licence its adopted items carry, or "Per item". */
export function licenceWords(r: SourceRow): string {
  if (isWorkspace(r)) return "Yours";
  if (r.licences.length === 0) return "—";
  return r.licences.length === 1 ? r.licences[0] : "Per item";
}

export const itemsOnWords = (r: SourceRow): string => `${r.source.on.toLocaleString("en-US")} of ${r.source.items.toLocaleString("en-US")}`;

/** On, Muted or Off: the word in the state badge (never colour alone). */
export function stateWord(r: Pick<SourceRow, "source">): "On" | "Muted" | "Off" {
  if (!r.source.enabled) return "Off";
  return r.source.muted ? "Muted" : "On";
}

export const updatesWords = (n: number): string => (n === 0 ? "None" : `${n} waiting`);

/** SY-20's drift column. A source with nothing adopted has nothing to drift. */
export function driftWords(r: SourceRow): string {
  if (!isWorkspace(r) && r.adopted === 0) return "Not adopted";
  if (r.drift === 0) return "None";
  return r.drift === 1 ? "1 to look at" : `${r.drift} to look at`;
}

/**
 * A source's one status (canvas v66): what most needs a look, as a mark and words. A source that
 * can't be listed first, then off or muted, then updates waiting, then drift; else up to date.
 */
export function sourceStatus(r: SourceRow): { mark: "failed" | "idle" | "paused" | "needs-you" | "done"; words: string } {
  if (r.source.error) return { mark: "failed", words: "Can't list it" };
  const state = stateWord(r);
  if (state === "Off") return { mark: "idle", words: "Off" };
  if (state === "Muted") return { mark: "paused", words: r.updates ? `Muted · ${r.updates === 1 ? "1 update" : `${r.updates} updates`}` : "Muted" };
  if (r.updates) return { mark: "needs-you", words: r.updates === 1 ? "1 update" : `${r.updates} updates` };
  if (r.drift && (isWorkspace(r) || r.adopted > 0)) return { mark: "needs-you", words: driftWords(r) };
  return { mark: "done", words: "Up to date" };
}

/** SY-20's filters. */
export const SHOWS = ["on", "muted", "updates", "drift"] as const;
export type Show = (typeof SHOWS)[number];

export function shows(r: SourceRow, show: Show | undefined): boolean {
  switch (show) {
    case undefined:
      return true;
    case "on":
      return stateWord(r) === "On";
    case "muted":
      return stateWord(r) === "Muted";
    case "updates":
      return r.updates > 0;
    case "drift":
      return r.drift > 0;
  }
}

export function showCounts(rows: SourceRow[]): Record<Show | "all", number> {
  const n = (s: Show) => rows.filter((r) => shows(r, s)).length;
  return { all: rows.length, on: n("on"), muted: n("muted"), updates: n("updates"), drift: n("drift") };
}

// ---------------------------------------------------------------------------------------------
// SY-22: a source's tree

/** An item's switch, as its row shows it. Muted means on, in a source that reaches no agent. */
export const itemOn = (i: IndexItem): boolean => i.state !== "off";

/** One line of the tree: a group (a plugin or a category) or an item. */
export type TreeLine =
  | { type: "group"; key: string; name: string; by: "plugin" | "category"; on: number; total: number; level: 0 }
  | { type: "item"; item: IndexItem; level: 0 | 1 };

/**
 * The source's items as SY-22's tree: grouped by the source's own categories, or by plugin when
 * it has none; items with neither stand at the top level. Groups and items keep the index's order.
 * A plugin's own item heads its group, so it isn't listed twice.
 */
export function tree(items: IndexItem[]): TreeLine[] {
  const groupOf = (i: IndexItem): { key: string; by: "plugin" | "category" } | null =>
    i.category ? { key: i.category, by: "category" } : i.plugin ? { key: i.plugin, by: "plugin" } : null;
  const plugins = new Set(items.filter((i) => i.kind === "plugin").map((i) => i.path));
  const out: TreeLine[] = [];
  const groups = new Map<string, { by: "plugin" | "category"; items: IndexItem[] }>();
  const order: (string | IndexItem)[] = [];
  for (const i of items) {
    // A marketplace plugin heads its parts' group.
    if (i.kind === "plugin" && items.some((x) => x.plugin === i.path)) {
      if (!groups.has(i.path)) {
        groups.set(i.path, { by: "plugin", items: [] });
        order.push(i.path);
      }
      continue;
    }
    const g = groupOf(i);
    if (!g) {
      order.push(i);
      continue;
    }
    if (!groups.has(g.key)) {
      groups.set(g.key, { by: g.by, items: [] });
      order.push(g.key);
    }
    groups.get(g.key)!.items.push(i);
  }
  for (const o of order) {
    if (typeof o !== "string") {
      out.push({ type: "item", item: o, level: 0 });
      continue;
    }
    const g = groups.get(o)!;
    out.push({ type: "group", key: o, name: o, by: plugins.has(o) ? "plugin" : g.by, on: g.items.filter(itemOn).length, total: g.items.length, level: 0 });
    for (const i of g.items) out.push({ type: "item", item: i, level: 1 });
  }
  return out;
}

/** Whether a group's switch shows on: its own setting when it has one, else whether anything in it is on. */
export function groupOn(line: Extract<TreeLine, { type: "group" }>, sw: SourceSwitches, items: IndexItem[]): boolean {
  if (line.by === "category") {
    const own = sw.categories[line.key];
    if (own !== undefined) return own;
  } else {
    const head = items.find((i) => i.kind === "plugin" && i.path === line.key);
    if (head) return itemOn(head);
  }
  return line.on > 0;
}

/** What a switch press asks the service for: `sources_switch`'s parameters. */
export function switchAsk(source: string, line: TreeLine, on: boolean): { source: string; set: "on" | "off"; category?: string; item?: string } {
  const set = on ? "on" : "off";
  if (line.type === "item") return { source, set, item: line.item.path };
  return line.by === "category" ? { source, set, category: line.key } : { source, set, item: line.key };
}

/** A short form of a commit or hash: seven characters, without `sha256:`. */
export function short(h: string | null | undefined): string {
  if (!h) return "—";
  const bare = h.replace(/^(sha256:|hash:sha256:|commit:|tree:|version:)/, "");
  return bare.length > 7 ? bare.slice(0, 7) : bare;
}

/** A drift finding's action: keep the edit, put the pinned bytes back, or nothing for the person here. */
export function driftActions(d: SourceDrift): ("keep" | "put-back")[] {
  return d.kind === "local" ? ["keep", "put-back"] : d.kind === "missing" ? ["put-back"] : [];
}

// ---------------------------------------------------------------------------------------------
// SY-23: the order of preference

/** The kinds SY-23 orders, as its tabs. */
export const ORDER_KINDS = ["skill", "harness", "rule"] as const;
export type OrderKind = (typeof ORDER_KINDS)[number];

/** A source's place for a kind: its own place for that kind, else its place in the order of sources. */
export const rankFor = (r: SourceRow, kind: string): number => r.ranks[kind] ?? r.source.rank;

/** The sources in their order for a kind, the workspace first (it is pinned there). */
export function orderFor(rows: SourceRow[], kind: string): SourceRow[] {
  return [...rows].sort((a, b) => Number(isWorkspace(b)) - Number(isWorkspace(a)) || rankFor(a, kind) - rankFor(b, kind) || a.source.id.localeCompare(b.source.id));
}

/** Moves one id up or down a list by `by` places, within bounds; the first `pinned` places don't move. */
export function moveId(ids: string[], id: string, by: number, pinned = 0): string[] {
  const from = ids.indexOf(id);
  if (from < pinned) return ids;
  const to = Math.min(ids.length - 1, Math.max(pinned, from + by));
  if (to === from) return ids;
  const out = [...ids];
  out.splice(from, 1);
  out.splice(to, 0, id);
  return out;
}

/** How many items of a kind are on in a source. */
export const onOf = (r: SourceRow, kind: string): number => r.kinds.find((k) => k.kind === kind)?.on ?? 0;

/** One name whose copy would come from another source after a new order. */
export type Switched = { name: string; from: string; to: string };

/**
 * What a new order changes (SY-23's right column): for each name more than one source holds, the
 * source whose copy is on and first, before and after. Items that are off never win.
 */
export function orderEffect(items: IndexItem[], before: string[], after: string[]): { switched: Switched[]; same: number } {
  const byName = new Map<string, IndexItem[]>();
  for (const i of items.filter((x) => x.state !== "off")) byName.set(i.name, [...(byName.get(i.name) ?? []), i]);
  const first = (copies: IndexItem[], ids: string[]) => [...copies].sort((a, b) => idx(ids, a.source) - idx(ids, b.source))[0]?.source;
  const switched: Switched[] = [];
  let same = 0;
  for (const [name, copies] of byName) {
    const was = first(copies, before);
    const now = first(copies, after);
    if (was && now && was !== now) switched.push({ name, from: was, to: now });
    else same += 1;
  }
  return { switched: switched.sort((a, b) => a.name.localeCompare(b.name)), same };
}

const idx = (ids: string[], id: string) => {
  const i = ids.indexOf(id);
  return i < 0 ? ids.length : i;
};

// ---------------------------------------------------------------------------------------------
// SY-24: overlaps (`sy_overlap::Report`, as `sources_overlaps` answers it)

export type Signal = "name" | "triggers" | "description" | "embedding" | "body-diff";
export type Score = { signal: Signal; score: number; shared: string[] };
export type Evidence = { loads?: number; verdict?: "holds" | "probation" | "regressed" | "dead"; updated?: string };
export type OverlapMember = { item: { source: string; path: string; kind?: string | null; name?: string | null }; evidence?: Evidence };
export type Overlap = {
  id: string;
  kind: "duplicate" | "conflicting-rules";
  members: OverlapMember[];
  signals: { signal: Signal; score: number }[];
  recommendation: { outcome: Outcome; reason: string };
  state: "open" | "proposed" | "applied" | "dismissed";
  proposal?: string;
  contradicts?: { lines: [string, string]; proposal?: string };
  found: string;
};
export type Outcome = "keep-first" | "combine" | "split-triggers" | "retire";
export type Cluster = { overlap: Overlap; why: Score[]; clash?: [string, string]; in_use?: { source: string; path: string } };
export type OverlapReport = { clusters: Cluster[]; notes: string[] };
export type OverlapsAnswer = { at: string | null; report: OverlapReport };

const SIGNAL_WORDS: Record<Signal, string> = {
  name: "Name",
  triggers: "Triggers",
  description: "Description",
  embedding: "Meaning (a text fingerprint)",
  "body-diff": "Body text",
};
export const signalWords = (s: Signal): string => SIGNAL_WORDS[s] ?? s;

/** What matched, for one signal: how alike, then the strongest shared words. */
export function matchWords(s: Score): string {
  const pct = `${Math.round(s.score * 100)}% alike`;
  const shared = s.shared.slice(0, 3).join(", ");
  return shared ? `${pct}: ${shared}` : pct;
}

const OUTCOME_WORDS: Record<Outcome, string> = {
  "keep-first": "Keep first",
  combine: "Combine",
  "split-triggers": "Split triggers",
  retire: "Retire",
};
export const outcomeWords = (o: Outcome): string => OUTCOME_WORDS[o];
export const OUTCOMES: Outcome[] = ["keep-first", "combine", "split-triggers", "retire"];

/** A member's name. */
export const memberName = (m: OverlapMember): string => m.item.name || m.item.path.split("/").pop() || m.item.path;

/** A cluster's title (`figma-use: 3 copies, one job`). */
export function clusterTitle(o: Overlap): string {
  const name = o.members[0] ? memberName(o.members[0]) : o.id;
  if (o.kind === "conflicting-rules") return `${name}: two rules that disagree`;
  return `${name}: ${o.members.length} copies, one job`;
}

/** A Candidate Card's evidence lines. */
export function evidenceLines(m: OverlapMember): string[] {
  const e = m.evidence ?? {};
  return [
    e.loads === undefined ? "No loads recorded" : `Loads ${e.loads} ${e.loads === 1 ? "time" : "times"} in 30 days`,
    e.verdict ? `Verdict: ${e.verdict}` : "No verdict yet",
    e.updated ? `Updated ${e.updated}` : null,
  ].filter((l): l is string => !!l);
}

/** Whether a member is the one an agent gets today. */
export const inUse = (c: Cluster, m: OverlapMember): boolean => !!c.in_use && c.in_use.source === m.item.source && c.in_use.path === m.item.path;

/** What a cluster's state says, when a person has moved it on. */
export function clusterState(o: Overlap): string | null {
  switch (o.state) {
    case "proposed":
      return "Proposed";
    case "applied":
      return "Applied";
    case "dismissed":
      return "Dismissed";
    default:
      return null;
  }
}

// ---------------------------------------------------------------------------------------------
// SY-25: the listener's inbox

export const INBOX_SHOWS = ["muted", "adopted"] as const;
export type InboxShow = (typeof INBOX_SHOWS)[number];

export const entryAdopted = (e: InboxEntry): boolean => e.changes.some((c) => c.adopted === true);

export function inboxShows(e: InboxEntry, show: InboxShow | undefined): boolean {
  if (show === "muted") return e.muted;
  if (show === "adopted") return entryAdopted(e);
  return true;
}

export function inboxCounts(entries: InboxEntry[]): Record<InboxShow | "all", number> {
  return { all: entries.length, muted: entries.filter((e) => e.muted).length, adopted: entries.filter(entryAdopted).length };
}

const KIND_ONE: Record<string, string> = { "mcp-server": "MCP server" };

/** One change in plain words: `New skill: review`, `review was changed`. */
export function changeWords(c: InboxChange): string {
  const kind = KIND_ONE[c.kind] ?? c.kind;
  switch (c.how) {
    case "added":
      return `New ${kind}: ${c.name}`;
    case "changed":
      return `${c.name} was changed`;
    case "removed":
      return `${c.name} was removed`;
  }
}

/** An entry's line in the list: its one change, or how many. */
export function entryTitle(e: InboxEntry): string {
  if (e.changes.length === 1) return changeWords(e.changes[0]);
  const n = (how: InboxChange["how"]) => e.changes.filter((c) => c.how === how).length;
  return [n("added") && `${n("added")} added`, n("changed") && `${n("changed")} changed`, n("removed") && `${n("removed")} removed`].filter(Boolean).join(", ");
}

/** What an entry is about beyond its title: muted, adopted, or an update stopped at the gate. */
export function entryTags(e: InboxEntry): string[] {
  return [
    e.muted ? "muted" : null,
    entryAdopted(e) ? "adopted" : null,
    e.changes.some((c) => c.gate) ? "waits at the adopt gate" : null,
    e.changes.some((c) => c.proposal) ? "update proposed" : null,
  ].filter((t): t is string => !!t);
}

/** `e41b7d0 → 9c02f5a · 2 added`: the commits an entry spans and what changed. */
export function commitsWords(e: InboxEntry): string {
  const at = (p: InboxEntry["from"]) => (p.commit ? short(p.commit) : p.version ?? "—");
  const what = e.changes.length === 1 ? `1 ${e.changes[0].how}` : entryTitle(e);
  return `${at(e.from)} → ${at(e.to)} · ${what}`;
}

/** Why an adopted item's update waits at the gate, in words. */
export function gateWords(c: InboxChange): string | null {
  const g = c.gate;
  if (!g) return null;
  const parts = [
    g.hidden?.length ? `hidden text (${g.hidden.length})` : null,
    g.tools?.length ? `new hooks or MCP servers: ${g.tools.join(", ")}` : null,
    g.licence ? `licence now ${g.licence}` : null,
  ].filter(Boolean);
  return `Waits at the adopt gate: ${parts.join("; ")}.`;
}

// ---------------------------------------------------------------------------------------------
// SY-21: connect

/** The indexes Synapse reads (D232), offered below the field as a second way in. */
export type IndexPick = { id: string; title: string; meta: string; kind: string; location?: string; icon: string };
export const INDEXES: IndexPick[] = [
  { id: "skills-sh", title: "skills.sh", meta: "Skill index · a skills-lock.json", kind: "skill-index", icon: "list--checked" },
  { id: "claude-plugins", title: "Claude plugin marketplace", meta: "Plugins · official list", kind: "plugin-marketplace", location: "anthropics/claude-plugins-official", icon: "download" },
  { id: "apm", title: "APM", meta: "A team's apm.yml", kind: "package-manifest", icon: "document" },
  { id: "mcp", title: "MCP registry", meta: "MCP servers · official", kind: "mcp-registry", location: "https://registry.modelcontextprotocol.io", icon: "plug" },
  { id: "git", title: "Git repo", meta: "owner/repo or a link", kind: "git-repo", icon: "git--repo" },
  { id: "folder", title: "Local folder", meta: "A folder on this computer", kind: "git-repo", icon: "folder" },
];

/** A connected source at an index's location, if one is. */
export function connectedAt(rows: SourceRow[], pick: IndexPick): SourceRow | undefined {
  return pick.location ? rows.find((r) => r.source.location === pick.location) : undefined;
}

/** What a listing holds, by kind: `38 plugins · 112 skills`. */
export function holdsWords(l: Pick<Listing, "items">): string {
  const by = new Map<string, number>();
  for (const i of l.items) by.set(i.kind, (by.get(i.kind) ?? 0) + 1);
  if (by.size === 0) return "Nothing it reads yet";
  return [...by.entries()].sort((a, b) => b[1] - a[1]).map(([k, n]) => countWords(n, k)).join(" · ");
}

/** The listener's schedule in words: `checked for changes daily`. */
export function everyWords(every: string): string {
  if (every === "off") return "not checked for changes";
  const m = /^P(?:(\d+)D)?(?:T(?:(\d+)H)?(?:(\d+)M)?)?$/.exec(every);
  if (!m) return `checked every ${every}`;
  const [, d, h, min] = m;
  if (d === "1" && !h && !min) return "checked for changes daily";
  if (d === "7" && !h && !min) return "checked for changes weekly";
  const parts = [d && `${d} ${d === "1" ? "day" : "days"}`, h && `${h} ${h === "1" ? "hour" : "hours"}`, min && `${min} ${min === "1" ? "minute" : "minutes"}`].filter(Boolean);
  return `checked every ${parts.join(" ")}`;
}
