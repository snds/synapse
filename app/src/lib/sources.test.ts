import assert from "node:assert/strict";
import { test } from "node:test";
import {
  changeWords, clusterTitle, commitsWords, driftActions, driftWords, entryTitle, everyWords, evidenceLines, gateWords, groupOn, holdsWords, inboxCounts,
  inboxShows, itemsOnWords, licenceWords, sourceStatus, matchWords, moveId, orderEffect, orderFor, showCounts, shows, short, stateWord, switchAsk, tree,
  type IndexItem, type InboxEntry, type SourceRow,
} from "./sources.ts";

function row(id: string, over: Partial<SourceRow> & { kind?: string; muted?: boolean; enabled?: boolean; rank?: number; on?: number; items?: number } = {}): SourceRow {
  const { kind = "git-repo", muted = false, enabled = true, rank = 1, on = 0, items = 0, ...rest } = over;
  return {
    source: { id, kind, location: id, enabled, muted, rank, items, on, live: muted ? 0 : on, format: "git", commit: null, version: null, listed_at: null, error: null, notes: [] },
    git_ref: null, every: "P1D", last_checked: null, check_error: null, licences: [], adopted: 0, updates: 0, drift: 0, connected: null, ranks: {}, kinds: [],
    ...rest,
  };
}

function item(source: string, path: string, over: Partial<IndexItem> = {}): IndexItem {
  return {
    source, source_kind: "git-repo", path, kind: "skill", name: path.split("/").pop()!, description: null, hash: null, plugin: null, category: null,
    version: null, dir: null, state: "on", by: "source", live: true, rank: 1, preferred: null, order: 1, ...over,
  };
}

test("SY-20 says each source's state in words, and filters by it", () => {
  const ws = row("vault", { kind: "workspace", on: 214, items: 214 });
  const muted = row("kw", { muted: true, items: 64, updates: 2 });
  const sp = row("sp", { on: 3, items: 27, licences: ["MIT"], adopted: 3, drift: 1 });
  assert.equal(licenceWords(ws), "Yours");
  assert.equal(licenceWords(sp), "MIT");
  assert.equal(licenceWords(row("x", { licences: ["MIT", "Apache-2.0"] })), "Per item");
  assert.equal(licenceWords(muted), "—");
  assert.equal(itemsOnWords(sp), "3 of 27");
  assert.equal(stateWord(muted), "Muted");
  assert.equal(stateWord(row("off", { enabled: false })), "Off");
  assert.equal(driftWords(muted), "Not adopted");
  assert.equal(driftWords(ws), "None");
  assert.equal(driftWords(sp), "1 to look at");
  assert.deepEqual(showCounts([ws, muted, sp]), { all: 3, on: 2, muted: 1, updates: 1, drift: 1 });
  assert.ok(shows(muted, "updates") && !shows(sp, "muted"));
});

test("a source's one status says what most needs a look", () => {
  assert.deepEqual(sourceStatus(row("ok", { on: 1, items: 2 })), { mark: "done", words: "Up to date" });
  assert.deepEqual(sourceStatus(row("kw", { muted: true, updates: 2 })), { mark: "paused", words: "Muted · 2 updates" });
  assert.deepEqual(sourceStatus(row("off", { enabled: false, updates: 1 })), { mark: "idle", words: "Off" });
  assert.deepEqual(sourceStatus(row("up", { updates: 1, drift: 1, adopted: 1 })), { mark: "needs-you", words: "1 update" });
  assert.deepEqual(sourceStatus(row("sp", { adopted: 3, drift: 1 })), { mark: "needs-you", words: "1 to look at" });
  assert.deepEqual(sourceStatus(row("na", { drift: 1 })), { mark: "done", words: "Up to date" });
  const broken = row("b");
  broken.source.error = "no such repo";
  assert.deepEqual(sourceStatus(broken), { mark: "failed", words: "Can't list it" });
});

test("SY-22's tree groups by category, or plugin, and a switch names the right target", () => {
  const items = [
    item("sp", "superpowers", { kind: "plugin" }),
    item("sp", "plugins/superpowers/skills/brainstorming", { plugin: "superpowers", category: "Planning" }),
    item("sp", "plugins/superpowers/skills/writing-plans", { plugin: "superpowers", category: "Planning", state: "off" }),
    item("sp", "plugins/superpowers/skills/tdd", { plugin: "superpowers" }),
    item("sp", "loose", { state: "muted", live: false }),
  ];
  const t = tree(items);
  const groups = t.filter((l) => l.type === "group").map((l) => (l.type === "group" ? `${l.name}:${l.by}:${l.on}/${l.total}` : ""));
  assert.deepEqual(groups, ["superpowers:plugin:1/1", "Planning:category:1/2"]);
  assert.equal(t.filter((l) => l.type === "item").length, 4, "the plugin heads its group, not listed twice");
  const planning = t.find((l) => l.type === "group" && l.key === "Planning")!;
  assert.deepEqual(switchAsk("sp", planning, false), { source: "sp", set: "off", category: "Planning" });
  const plugin = t.find((l) => l.type === "group" && l.key === "superpowers")!;
  assert.deepEqual(switchAsk("sp", plugin, true), { source: "sp", set: "on", item: "superpowers" });
  assert.equal(groupOn(planning as Extract<typeof planning, { type: "group" }>, { categories: { Planning: false }, items: {} }, items), false);
  assert.equal(groupOn(plugin as Extract<typeof plugin, { type: "group" }>, { categories: {}, items: {} }, items), true);
});

test("hashes and commits are shortened; drift offers keep and put back for a hand edit", () => {
  assert.equal(short("sha256:7c1e94b2aa"), "7c1e94b");
  assert.equal(short("hash:sha256:915310c8"), "915310c");
  assert.equal(short(null), "—");
  const d = { kind: "local", source: "s", item: "i", pinned: "x", summary: "edited" } as const;
  assert.deepEqual(driftActions(d), ["keep", "put-back"]);
  assert.deepEqual(driftActions({ ...d, kind: "upstream" }), []);
});

test("SY-23 keeps the workspace first and says which copies would switch source", () => {
  const rows = [row("b", { rank: 3 }), row("vault", { kind: "workspace", rank: 2 }), row("a", { rank: 1, ranks: { skill: 5 } })];
  assert.deepEqual(orderFor(rows, "skill").map((r) => r.source.id), ["vault", "b", "a"]);
  assert.deepEqual(orderFor(rows, "rule").map((r) => r.source.id), ["vault", "a", "b"]);
  assert.deepEqual(moveId(["vault", "b", "a"], "a", -1, 1), ["vault", "a", "b"]);
  assert.deepEqual(moveId(["vault", "b", "a"], "b", -1, 1), ["vault", "b", "a"], "nothing moves above the pin");
  assert.deepEqual(moveId(["vault", "b", "a"], "vault", 1, 1), ["vault", "b", "a"]);
  const items = [item("b", "skill-creator"), item("a", "skill-creator"), item("vault", "figma-use"), item("a", "figma-use"), item("a", "off-one", { state: "off" })];
  const e = orderEffect(items, ["vault", "b", "a"], ["vault", "a", "b"]);
  assert.deepEqual(e.switched, [{ name: "skill-creator", from: "b", to: "a" }]);
  assert.equal(e.same, 1);
});

test("SY-24's words: signals, evidence and the title", () => {
  assert.equal(matchWords({ signal: "name", score: 0.912, shared: ["figma", "use"] }), "91% alike: figma, use");
  assert.equal(matchWords({ signal: "body-diff", score: 0.72, shared: [] }), "72% alike");
  const m = { item: { source: "vault", path: "skills/figma-use", name: "figma-use" } };
  assert.deepEqual(evidenceLines(m), ["No loads recorded", "No verdict yet"]);
  assert.deepEqual(evidenceLines({ ...m, evidence: { loads: 41, verdict: "holds", updated: "2026-11-10" } }), ["Loads 41 times in 30 days", "Verdict: holds", "Updated 2026-11-10"]);
  const o = { id: "ov-1", kind: "duplicate" as const, members: [m, m, m], signals: [], recommendation: { outcome: "combine" as const, reason: "" }, state: "open" as const, found: "" };
  assert.equal(clusterTitle(o), "figma-use: 3 copies, one job");
});

test("SY-25's inbox: titles, filters, commits and why an update waits", () => {
  const e = (over: Partial<InboxEntry>): InboxEntry => ({
    id: "1", source: "kw", at: "2026-11-16T09:12:00Z", muted: true, from: { commit: "e41b7d0aa" }, to: { commit: "9c02f5abb" },
    changes: [{ path: "design/a11y", kind: "skill", name: "accessibility-review", how: "added" }], ...over,
  });
  assert.equal(entryTitle(e({})), "New skill: accessibility-review");
  assert.equal(commitsWords(e({})), "e41b7d0 → 9c02f5a · 1 added");
  const two = e({ changes: [...e({}).changes, { path: "x", kind: "skill", name: "write-spec", how: "changed", adopted: true, gate: { hidden: [], tools: ["hook hooks/hooks.json"] } }] });
  assert.equal(entryTitle(two), "1 added, 1 changed");
  assert.equal(changeWords(two.changes[1]), "write-spec was changed");
  assert.equal(gateWords(two.changes[1]), "Waits at the adopt gate: new hooks or MCP servers: hook hooks/hooks.json.");
  assert.deepEqual(inboxCounts([e({}), two, e({ muted: false })]), { all: 3, muted: 2, adopted: 1 });
  assert.ok(inboxShows(two, "adopted") && !inboxShows(e({}), "adopted"));
});

test("SY-21 says what a listing holds and how often it is checked", () => {
  assert.equal(holdsWords({ items: [] }), "Nothing it reads yet");
  const i = (kind: string) => ({ path: kind, kind, name: kind, hash: null });
  assert.equal(holdsWords({ items: [i("skill"), i("skill"), i("plugin")] }), "2 skills · 1 plugin");
  assert.equal(everyWords("P1D"), "checked for changes daily");
  assert.equal(everyWords("PT6H"), "checked every 6 hours");
  assert.equal(everyWords("off"), "not checked for changes");
});
