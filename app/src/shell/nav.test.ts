// The shell's rules without a browser: the breadcrumb, the current item at every address, the
// status line's order, and the needs-you block's words and what each place leaves out of it.
// Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { live } from "../shared/live.ts";
import { needsYou, type Run, type Waiting } from "../shared/needs-you.ts";
import { ADDRESS, PLACES, crumbs, shownIn, currentItem, hrefTo, isPlace, placeLabel, placeOf } from "./nav.ts";
import { blockWords, ownAt } from "./needs-you-words.ts";
import { liveWords, statusWords, count3 } from "./status.ts";

test("the sidebar's groups, in the drawn order, under their 2026-11 names", () => {
  const shown = PLACES.map((g) => [g.group, shownIn(g.group).map((i) => i.label)]);
  assert.deepEqual(shown, [
    ["Start", ["Overview", "Graph"]],
    ["Library", ["Library", "Skills", "Harnesses"]],
    ["Workspace", ["Knowledge", "Checks"]],
    ["Work", ["Projects", "Devices"]],
    ["Agent apps", ["Agents"]],
  ]);
  // Places with no row of their own keep a row current, and the command menu still lists them.
  const at = Object.fromEntries(PLACES.flatMap((g) => g.items).filter((i) => i.at).map((i) => [i.id, i.at]));
  assert.deepEqual(at, { workspace: "library", history: "projects", coordination: "projects" });
  assert.equal(placeLabel("import"), "Imports");
  assert.equal(placeLabel("create"), "New workspace");
  for (const g of PLACES) for (const i of g.items) assert.ok(isPlace(i.id) && ADDRESS[i.id].startsWith("/"));
});

test("the place an address belongs to is what it always was", () => {
  assert.equal(placeOf("/"), "home");
  assert.equal(placeOf("/health"), "health");
  assert.equal(placeOf("/skill"), "skills");
  assert.equal(placeOf("/nowhere"), "home");
});

test("the current item at every address", () => {
  const at: [string, Record<string, unknown>, string | null][] = [
    ["/", {}, "home"],
    ["/skills", {}, "skills"],
    ["/skill", { path: "03-skills/ux-copy/SKILL.md" }, "skills"],
    ["/library", {}, "library"],
    // Graph has its own row (G8).
    ["/graph", { view: "list" }, "graph"],
    ["/harnesses", { tab: "runs" }, "harnesses"],
    // Fixes keeps Checks; Tools has its row under Library (G8).
    ["/health", {}, "health"],
    ["/health", { tab: "fixes", fix: "1" }, "health"],
    ["/health", { tab: "tools" }, "tools"],
    // Places with no row of their own keep the row they sit with (G8).
    ["/projects", {}, "projects"],
    ["/history", {}, "projects"],
    ["/coordination", {}, "projects"],
    ["/workspace", {}, "library"],
    ["/agents", {}, "agents"],
    ["/agents", { app: "claude-code" }, "agents:claude-code"],
    ["/settings", { section: "about" }, "settings"],
    // Search's own item is current on Search.
    ["/search", { q: "palette" }, "search"],
    // Under no section: nothing is current.
    ["/import", {}, null],
    ["/import", { new: true }, null],
    ["/merge", {}, null],
    ["/create", {}, null],
    ["/welcome", {}, null],
    ["/nowhere", {}, null],
    ["/home", {}, null],
  ];
  for (const [path, search, want] of at) assert.equal(currentItem(path, search), want, `${path} ${JSON.stringify(search)}`);
});

test("links are hash addresses", () => {
  assert.equal(hrefTo("/"), "#/");
  assert.equal(hrefTo("/health", { tab: "fixes", fix: undefined }), "#/health?tab=fixes");
  assert.equal(hrefTo("/agents", { app: "claude-code" }), "#/agents?app=claude-code");
});

test("the breadcrumb: the workspace, the place, the view; every step but the last a link", () => {
  const names = { workspace: "Personal" };
  assert.deepEqual(crumbs("/", {}, names), [{ label: "Personal", href: "#/" }, { label: "Overview" }]);
  assert.deepEqual(crumbs("/health", {}, names), [{ label: "Personal", href: "#/" }, { label: "Checks", href: "#/health" }, { label: "Failing" }]);
  assert.deepEqual(crumbs("/health", { show: "upkeep" }, names), [{ label: "Personal", href: "#/" }, { label: "Checks", href: "#/health" }, { label: "Upkeep" }]);
  assert.deepEqual(crumbs("/health", { tab: "tools" }, names), [{ label: "Personal", href: "#/" }, { label: "Library", href: "#/sources" }, { label: "Tools" }]);
  assert.deepEqual(crumbs("/sources", {}, names), [{ label: "Personal", href: "#/" }, { label: "Library" }]);
  assert.deepEqual(crumbs("/health", { show: "migration", check: "identity.present" }, names).at(-1), { label: "Migration" });
  assert.deepEqual(crumbs("/health", { tab: "fixes" }, names), [{ label: "Personal", href: "#/" }, { label: "Checks", href: "#/health" }, { label: "Fixes" }]);
  assert.deepEqual(crumbs("/harnesses", { tab: "checkers" }, names).map((c) => c.label), ["Personal", "Harnesses", "Checkers"]);
  // Graph is a place of its own (G8): the workspace, then Graph.
  assert.deepEqual(crumbs("/graph", {}, names), [{ label: "Personal", href: "#/" }, { label: "Graph" }]);
  assert.deepEqual(crumbs("/skill", { path: "03-skills/ux-copy/SKILL.md" }, names), [{ label: "Personal", href: "#/" }, { label: "Skills", href: "#/skills" }, { label: "ux-copy" }]);
  assert.deepEqual(crumbs("/settings", { section: "about" }, { ...names, section: "About" }).map((c) => [c.label, !!c.href]), [["Personal", true], ["Settings", true], ["About", false]]);
  assert.deepEqual(crumbs("/agents", { app: "codex" }, { ...names, agent: "Codex" }).map((c) => c.label), ["Personal", "Agents", "Codex"]);
  assert.deepEqual(crumbs("/import", {}, names).map((c) => c.label), ["Personal", "Imports"]);
  assert.deepEqual(crumbs("/create", {}, names).map((c) => c.label), ["Personal", "New workspace"]);
  // Search stands alone (cross-app decisions 6); first run has no shell and no breadcrumb.
  assert.deepEqual(crumbs("/search", { q: "x" }, names), [{ label: "Search" }]);
  assert.deepEqual(crumbs("/welcome", {}, names), []);
  assert.deepEqual(crumbs("/nowhere", {}, names).map((c) => c.label), ["Personal", "Not found"]);
  // Before the workspace is read there is no name to show, and the place still stands.
  assert.deepEqual(crumbs("/health", {}), [{ label: "Checks", href: "#/health" }, { label: "Failing" }]);
  // The last step is never a link, whatever it is.
  for (const path of Object.values(ADDRESS)) assert.equal(crumbs(path, {}, names).at(-1)?.href, undefined, path);
});

test("counts in mono: a plain number, a comma from 1,0, as Unicron 2's formatCount writes them", async () => {
  assert.deepEqual([0, 7, 12, 248, 1204].map(count3), ["0", "7", "12", "248", "1,204"]);
  // The same as the core's own, read from the installed package (plain JavaScript, no React).
  const { formatCount } = await import(new URL("../../node_modules/@unicron/ui/dist/lib/format.js", import.meta.url).href);
  for (const n of [0, 1, 7, 12, 99, 100, 248, 999, 1000, 1204, 123456]) assert.equal(count3(n), formatCount(n), String(n));
});

const fix = { id: "fix-1", state: "running", files: 55, results: Array(12).fill({}), in_progress: ["a.md"] };
const scan = { id: "imp-1", name: "old-notes", state: "scanning", passes: [{ state: "complete" }, { state: "running" }, { state: "waiting" }] };
const tool = { id: "t-1", tool: "workspace-doctor", run: "check", state: "running" };

test("the status line's words for each running thing", () => {
  const [f] = live({ fixes: [fix] });
  assert.deepEqual(liveWords(f), { kind: "live", text: "Fixing · 12 of 55", progress: { value: 12, max: 55 }, stop: "fix-1", announce: "An agent is fixing 55 files." });
  // Asked to stop, it can't be stopped again.
  const [s] = live({ fixes: [{ ...fix, state: "stopping" }] });
  assert.equal(liveWords(s).text, "Stopping · 1 in hand");
  assert.equal(liveWords(s).stop, undefined);
  assert.equal(liveWords(live({ imports: [scan] })[0]).text, "Scanning · pass 2 of 3");
  assert.equal(liveWords(live({ tools: [tool] })[0], () => "Doctor").text, "Running · Doctor");
  assert.equal(liveWords(live({ tools: [tool] })[0]).text, "Running · workspace-doctor");
  assert.equal(liveWords(live({ reading: { workspace: "Personal" } })[0]).text, "Checking · Personal");
});

test("the status line's priority: the live item first, then the place's fact; two at most", () => {
  const all = live({ fixes: [fix], imports: [scan], tools: [tool] });
  // A run you can stop comes before a scan, a scan before a tool; one live item shows.
  assert.deepEqual(statusWords({ live: all, place: "library", checked: "15:37" }).map((w) => w.text), ["Fixing · 12 of 55", "Checked · 15:37"]);
  assert.deepEqual(statusWords({ live: all.slice(1), place: "library", checked: "15:37" }).map((w) => w.text), ["Scanning · pass 2 of 3", "Checked · 15:37"]);
  // A workspace being opened is what the person just asked for: it leads.
  assert.equal(statusWords({ opening: "Client work", live: all, place: "home", checked: "15:37" })[0].text, "Opening · Client work");
  // While the workspace is read, the read's item stands where the fact will be.
  assert.deepEqual(statusWords({ live: live({ reading: { workspace: "Personal" } }), place: "home", checked: "15:37" }).map((w) => w.text), ["Checking · Personal"]);
  // Nothing running: the fact alone. It is "Check again" on the Overview and on Checks only.
  const fact = (place: "home" | "health" | "skills") => statusWords({ live: [], place, checked: "15:37" });
  assert.deepEqual(fact("home"), [{ kind: "fact", text: "Checked · 15:37", again: true }]);
  assert.deepEqual(fact("health"), [{ kind: "fact", text: "Checked · 15:37", again: true }]);
  assert.deepEqual(fact("skills"), [{ kind: "fact", text: "Checked · 15:37", again: false }]);
  // Before the first read there is no fact to show.
  assert.deepEqual(statusWords({ live: [], place: "home" }), []);
});

const person = (id: string) => ({ id, level: "must", class: "person", result: "not-run", counted: false });
const run = (id: string, at: string, over: Partial<Run> = {}): Run => ({
  run: id, task: `task ${id}`, at, result: "blocked", blocked: { reason: "needs-person" }, criteria: [person("reads-true")], decisions: {}, project: "07-projects/26-app/SESSION-STATE.md", ...over,
});
const waiting: Waiting = {
  calls: [{ n: 1, service: "linear", identity: "linear-personal", tool: "create_issue", deadline: 5000 }],
  proposals: [
    { id: "1-fix", title: "Fix 1 issue in 1 file", state: "proposed" },
    { id: "2-harness", title: "Harness research.finding v2", state: "proposed" },
  ],
  harnessChanges: [{ id: "2-harness", title: "Harness research.finding v2", state: "proposed" }],
  setup: [{ id: "req-2", installer: "projects-pointer", state: "waiting", created: 20 }],
  runs: [run("run-a", "2026-10-28T10:00:00Z")],
};

test("the needs-you block's priority and its words", () => {
  const n = needsYou(waiting);
  // A call first, and the title's // +n counts the other kinds: 2 proposals, 1 setup change, 1 run.
  assert.equal(n.first?.kind, "call");
  assert.equal(n.more, 4);
  assert.deepEqual(blockWords(n.first!, () => "Linear"), {
    title: "Agent asks", deadline: 5000, body: "create_issue on Linear, as linear-personal", action: { label: "Answer", go: { ask: true } },
  });
  const [proposals, setup, runs] = n.rest.map((need) => blockWords(need));
  assert.equal(proposals.title, "Awaiting your review · 2 changes");
  assert.equal(proposals.body, "Fix 1 issue in 1 file · Harness research.finding v2");
  assert.deepEqual(proposals.action, { label: "Review", go: { to: "/health", search: { tab: "fixes", fix: "1-fix" } } });
  assert.deepEqual(proposals.secondary, { label: "See all", go: { to: "/health", search: { tab: "fixes" } } });
  assert.equal(setup.title, "Setup changes · 1");
  assert.deepEqual(setup.action, { label: "Review", go: { to: "/settings", search: { section: "workspace", details: "upkeep" } } });
  assert.equal(setup.secondary, undefined);
  assert.equal(runs.title, "Runs to decide · 1");
  assert.equal(runs.body, "task run-a · 26-app");
  assert.deepEqual(runs.action, { label: "Decide", go: { to: "/harnesses", search: { run: "run-a" } } });
  assert.deepEqual(runs.secondary, { label: "See all", go: { to: "/projects", search: { project: "07-projects/26-app/SESSION-STATE.md" } } });
});

test("a paused write: who waits, for what, and the way to choose", () => {
  const pause = { session: "cx-1", surface: "codex", control: "advised", path: "src/main.rs", holder: "cc-1", holder_surface: "claude-code", why: "", held_s: null };
  const words = blockWords(needsYou({ pauses: [pause] }).first!);
  assert.equal(words.title, "Paused write · 1");
  assert.equal(words.body, "Codex can't save main.rs. Claude Code has it.");
  assert.deepEqual(words.action, { label: "Choose", go: { to: "/coordination", search: { view: "collision", session: "cx-1", path: "src/main.rs" } } });
  assert.match(blockWords(needsYou({ pauses: [{ ...pause, held_s: 600 }] }).first!).body, /has it until \d\d:\d\d\.$/);
  assert.equal(needsYou({ pauses: [pause] }, ownAt("/coordination")).first, null);
});

test("the block's nouns agree in number, and harness changes go to Harnesses", () => {
  const one = needsYou({ proposals: [{ id: "1-fix", title: "Fix 1 issue in 1 file" }] });
  assert.equal(blockWords(one.first!).title, "Awaiting your review · 1 fix");
  const changes = needsYou({ proposals: waiting.harnessChanges, harnessChanges: waiting.harnessChanges });
  const words = blockWords(changes.first!);
  assert.equal(words.title, "Awaiting your review · 1 harness change");
  assert.deepEqual(words.action.go, { to: "/harnesses", search: { tab: "review", proposal: "2-harness" } });
  assert.deepEqual(words.secondary?.go, { to: "/harnesses", search: { tab: "review" } });
  // A run with no project goes to Harnesses' runs.
  const loose = needsYou({ runs: [run("run-x", "2026-10-28T10:00:00Z", { project: null })] });
  assert.deepEqual(blockWords(loose.first!).secondary?.go, { to: "/harnesses", search: { tab: "runs" } });
  assert.equal(blockWords(loose.first!).body, "task run-x");
});

test("the block is suppressed on the place that lists its kind", () => {
  const rest: Waiting = { ...waiting, calls: [] };
  const first = (path: string, search: Record<string, unknown> = {}) => needsYou(rest, ownAt(path, search)).first;
  // Anywhere else, proposals lead.
  // The Overview and Agents ask list all that can wait, so only what runs out shows there.
  assert.equal(first("/"), null);
  assert.equal(first("/asks"), null);
  assert.equal(needsYou(waiting, ownAt("/")).first?.kind, "call");
  assert.equal(first("/health")?.kind, "proposals");
  // Fixes lists the fixes: the harness change still waits there.
  const onFixes = first("/health", { tab: "fixes" });
  assert.deepEqual(onFixes?.kind === "proposals" && [onFixes.fixes, onFixes.harnessChanges], [0, 1]);
  // The Harnesses list has its Proposed section: the fix still waits there; its other views list nothing of it.
  const onHarnesses = first("/harnesses");
  assert.deepEqual(onHarnesses?.kind === "proposals" && [onHarnesses.fixes, onHarnesses.harnessChanges], [1, 0]);
  assert.deepEqual(ownAt("/harnesses", { tab: "runs" }), {});
  assert.deepEqual(ownAt("/harnesses", { tab: "review", proposal: "2-harness" }), { harnessChanges: true });
  // Upkeep's details list the setup changes, by either address.
  assert.deepEqual(ownAt("/settings", { section: "workspace", details: "upkeep" }), { setup: true });
  assert.deepEqual(ownAt("/settings", { section: "upkeep" }), { setup: true });
  assert.deepEqual(ownAt("/settings", { section: "about" }), {});
  // A run's own detail leaves that run out: with nothing else waiting, no block.
  assert.equal(needsYou({ runs: waiting.runs }, ownAt("/harnesses", { run: "run-a", tab: "runs" })).first, null);
  assert.equal(needsYou({ runs: waiting.runs }, ownAt("/harnesses", { run: "another", tab: "runs" })).first?.kind, "runs");
});

test("what agents ask sits under the Overview", () => {
  assert.equal(placeOf("/asks"), "home");
  assert.equal(currentItem("/asks", {}), "home");
  assert.deepEqual(crumbs("/asks", { ask: "change:1" }, { workspace: "Personal" }), [
    { label: "Personal", href: "#/" },
    { label: "Overview", href: "#/" },
    { label: "Agents ask" },
  ]);
});

test("what runs out, in a row's words", async () => {
  const { timedWords } = await import("./needs-you-words.ts");
  const call = timedWords({ kind: "call", count: 1, call: { n: 1, service: "linear", identity: "linear-personal", tool: "create_issue", deadline: 5 } }, () => "Linear");
  assert.deepEqual([call.title, call.line, call.button, call.deadline], ["Create issue in Linear", "An agent asks, as linear-personal.", "Answer", 5]);
});

test("a draft gathered from local knowledge (L1.7) sits under Knowledge", () => {
  assert.equal(placeOf("/draft"), "library");
  assert.equal(currentItem("/draft", {}), "library");
  assert.deepEqual(crumbs("/draft", { id: "gather-1" }, { workspace: "Personal" }), [
    { label: "Personal", href: "#/" },
    { label: "Knowledge", href: "#/library" },
    { label: "New draft" },
  ]);
});
