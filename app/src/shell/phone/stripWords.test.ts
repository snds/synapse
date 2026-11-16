// The phone's strip, the Now sheet's rows and the tab rules (the briefs' Y-02). Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { needsYou, waitingCount, type Run, type Waiting } from "../../shared/needs-you.ts";
import type { Live } from "../../shared/live.ts";
import { runningRows, waitingRows } from "./now.ts";
import { stripMeta, stripWords, type StripWords } from "./stripWords.ts";
import { createRows, nextTrail, ownCreate, phoneScreen, stepWorkspace, tabOverline, TABS } from "./tabs.ts";

const person = (id: string) => ({ id, level: "must", class: "person", result: "not-run", counted: false });
const run = (id: string, at: string): Run => ({
  run: id, task: `task ${id}`, at, result: "blocked", blocked: { reason: "needs-person" }, criteria: [person("reads-true")], decisions: {}, project: "07-projects/26-app/SESSION-STATE.md",
});
const call = { n: 1, service: "linear", identity: "linear-personal", tool: "create_issue", deadline: 120_000 };
const fix = { id: "001-fix", title: "Fix 1 issue in 1 file", state: "proposed" };
const harness = { id: "002-harness", title: "Harness research.finding v2", state: "proposed" };
const setup = { id: "req-2", installer: "projects-pointer", state: "waiting", created: 20 };
const everything: Waiting = { calls: [call], proposals: [fix, harness], harnessChanges: [harness], setup: [setup], runs: [run("run-a", "2026-10-28T10:00:00Z")] };
const fixing: Live = { kind: "fix", id: "job-1", done: 12, of: 55, stopping: false, left: 2 };
const reading: Live = { kind: "read", workspace: "Personal" };
const service = (id: string) => (id === "linear" ? "Linear" : id);

const strip = (w: Waiting, live: Live[] = [], more: Partial<Parameters<typeof stripWords>[0]> = {}) =>
  stripWords({ needs: needsYou(w), live, place: "skills", service, ...more });

test("the strip's priority: a call, proposals, setup changes, runs, then what runs, then the count", () => {
  // 1. An agent's call, counting down, before everything else.
  const s1 = strip(everything, [fixing])!;
  assert.equal(s1.tone, "needs-you");
  assert.equal(s1.meta, "Agent asks");
  assert.equal(s1.deadline, 120_000);
  assert.equal(s1.title, "create_issue on Linear");
  assert.deepEqual(s1.action, { label: "Answer", go: { ask: true } });
  assert.equal(s1.more, 4);
  // 2. Proposals: the first one's title, and Review opens it.
  const s2 = strip({ ...everything, calls: [] }, [fixing])!;
  assert.equal(s2.meta, "Awaiting your review // 002");
  assert.equal(s2.title, "Fix 1 issue in 1 file");
  assert.deepEqual(s2.action, { label: "Review", go: { to: "/health", search: { tab: "fixes", fix: "001-fix" } } });
  assert.equal(s2.more, 2);
  // A harness change alone is reviewed in Harnesses.
  assert.deepEqual(strip({ proposals: [harness], harnessChanges: [harness] })!.action?.go, { to: "/harnesses", search: { tab: "review", proposal: "002-harness" } });
  // 3. Setup changes.
  const s3 = strip({ setup: [setup], runs: everything.runs }, [fixing])!;
  assert.equal(s3.meta, "Setup changes // 001");
  assert.equal(s3.title, "An agent asked for setup changes");
  assert.deepEqual(s3.action, { label: "Review", go: { to: "/settings", search: { section: "workspace", details: "upkeep" } } });
  assert.equal(s3.more, 1);
  // 4. Runs to decide: the first run's task.
  const s4 = strip({ runs: everything.runs }, [fixing])!;
  assert.equal(s4.meta, "Runs to decide // 001");
  assert.equal(s4.title, "task run-a");
  assert.deepEqual(s4.action, { label: "Decide", go: { to: "/harnesses", search: { run: "run-a" } } });
  assert.equal(s4.more, undefined);
  // 5. What is running, in the live tone, with no action.
  const s5 = strip({}, [fixing, reading])!;
  assert.equal(s5.tone, "live");
  assert.equal(s5.meta, "Fixing // 012 of 055");
  assert.equal(s5.title, "An agent is fixing 55 files");
  assert.deepEqual(s5.progress, { value: 12, max: 55 });
  assert.equal(s5.action, undefined);
  assert.equal(strip({}, [reading])!.meta, "Checking // Personal");
  // Nothing waits and nothing runs: no strip on a place that has no count of its own.
  assert.equal(strip({}), null);
});

test("every strip that waits on you is yellow and has its action; none that runs does", () => {
  for (const w of [everything, { ...everything, calls: [] }, { setup: [setup] }, { runs: everything.runs }] as Waiting[]) {
    const s: StripWords = strip(w, [fixing])!;
    assert.equal(s.tone, "needs-you");
    assert.ok(s.action);
    assert.ok(!s.scrolledOnly, "a needs-you strip shows on every screen, scrolled or not");
  }
});

test("with nothing waiting or running, the scrolled Overview and Checks show the failing count, plainly", () => {
  for (const place of ["home", "health"] as const) {
    const s = strip({}, [], { place, failing: 6 })!;
    assert.equal(s.tone, "neutral", "a count is not an agent at work");
    assert.equal(s.meta, "Checks // 006 failing");
    assert.equal(s.scrolledOnly, true);
    assert.equal(s.action, undefined);
  }
  assert.equal(strip({}, [], { place: "home", failing: 0 })!.meta, "Checks // 000 failing");
  assert.equal(strip({}, [], { place: "home", failing: 1 })!.title, "1 check needs a fix");
  // Not before the workspace is read, and not on other places.
  assert.equal(strip({}, [], { place: "home" }), null);
  assert.equal(strip({}, [], { place: "library", failing: 6 }), null);
  // A run, or a request, comes first there too.
  assert.equal(strip({}, [reading], { place: "home", failing: 6 })!.tone, "live");
  assert.equal(strip({ setup: [setup] }, [], { place: "health", failing: 6 })!.tone, "needs-you");
});

test("a workspace being opened comes before anything else running", () => {
  const s = strip({}, [fixing], { opening: "Work" })!;
  assert.equal(s.meta, "Opening // Work");
  assert.equal(s.tone, "live");
});

test("the meta line ends with how many things of another kind wait", () => {
  assert.equal(stripMeta({ meta: "Agent asks", more: 2 }, "01:42"), "Agent asks // 01:42 // +2");
  assert.equal(stripMeta({ meta: "Agent asks" }, "45 S"), "Agent asks // 45 S");
  assert.equal(stripMeta({ meta: "Awaiting your review // 002", more: 1 }), "Awaiting your review // 002 // +1");
  assert.equal(stripMeta({ meta: "Runs to decide // 003" }), "Runs to decide // 003");
});

test("the Now sheet lists every waiting thing once, calls first, each with its own action", () => {
  const rows = waitingRows(everything, service);
  assert.deepEqual(rows.map((r) => [r.key, r.action]), [
    ["call:1", "Answer"], ["fix:001-fix", "Review"], ["harness:002-harness", "Review"], ["setup:req-2", "Review"], ["run:run-a", "Decide"],
  ]);
  assert.equal(rows[0].title, "create_issue on Linear");
  assert.equal(rows[0].deadline, 120_000);
  assert.equal(rows[4].meta, "Run // 26-app");
  // The same things the block and the strip count.
  assert.equal(rows.length, waitingCount(needsYou(everything)));
  assert.deepEqual(waitingRows({}), []);
  // What is settled doesn't wait.
  assert.deepEqual(waitingRows({ proposals: [{ ...fix, state: "applied" }], setup: [{ ...setup, state: "applied" }] }), []);
});

test("the Now sheet's running rows: a fix can be stopped until it is asked to", () => {
  const rows = runningRows([fixing, { kind: "scan", id: "imp-1", name: "notes", pass: 2, of: 5 }, reading]);
  assert.deepEqual(rows.map((r) => r.title), ["Fixing // 012 of 055", "Scanning // pass 002 of 005", "Checking // Personal"]);
  assert.equal(rows[0].stop, "job-1");
  assert.equal(rows[1].stop, undefined);
  assert.equal(runningRows([{ ...fixing, stopping: true }])[0].stop, undefined);
});

test("the tabs: four roots; Checks, Projects and History keep Overview active; the rest are pushed", () => {
  assert.deepEqual(TABS.map((t) => [t.id, t.icon, t.root]), [["overview", "dashboard", "/"], ["skills", "skill-level", "/skills"], ["knowledge", "book", "/library"], ["harnesses", "flow", "/harnesses"]]);
  for (const t of TABS) assert.deepEqual(phoneScreen(t.root), { kind: "root", tab: t.id, back: t.root });
  for (const path of ["/projects", "/history"]) assert.deepEqual(phoneScreen(path), { kind: "hub", tab: "overview", back: "/" });
  // A record History's list opens is pushed, with History as its way back (Y-22, "Phone").
  for (const open of [{ override: "ovr-1" }, { run: "tool:run-2" }]) assert.deepEqual(phoneScreen("/history", open), { kind: "pushed", tab: null, back: "/history" });
  // So is a project, with Projects as its way back (Y-17, "Phone").
  assert.deepEqual(phoneScreen("/projects", { project: "07-projects/a/SESSION-STATE.md" }), { kind: "pushed", tab: null, back: "/projects" });
  // Checks is a pushed screen, as Mobile / 03 draws it: back, no tab bar. An open item goes back to its list.
  assert.deepEqual(phoneScreen("/health"), { kind: "pushed", tab: null, back: "/" });
  assert.deepEqual(phoneScreen("/health", { tab: "fixes" } as never), { kind: "pushed", tab: null, back: "/" });
  for (const open of [{ check: "links.resolve" }, { issue: "a:b" }, { fix: "001" }, { run: "run-2" }]) assert.deepEqual(phoneScreen("/health", open), { kind: "pushed", tab: null, back: "/health" });
  // Harnesses' Review is pushed (Mobile / 02), with or without a change open; its way back is Harnesses.
  assert.deepEqual(phoneScreen("/harnesses", { tab: "review" }), { kind: "pushed", tab: null, back: "/harnesses" });
  assert.deepEqual(phoneScreen("/harnesses", { tab: "review", proposal: "002" }), { kind: "pushed", tab: null, back: "/harnesses" });
  assert.deepEqual(phoneScreen("/harnesses", { tab: "runs" }), { kind: "root", tab: "harnesses", back: "/harnesses" });
  // An item a tab's list opens is a pushed screen with a way back to the list (Mobile / 06, 09, 11).
  assert.deepEqual(phoneScreen("/skills", { skill: "03-skills/a/SKILL.md" }), { kind: "pushed", tab: null, back: "/skills" });
  assert.deepEqual(phoneScreen("/library", { file: "a.md" }), { kind: "pushed", tab: null, back: "/library" });
  assert.deepEqual(phoneScreen("/harnesses", { harness: "visual-qa" }), { kind: "pushed", tab: null, back: "/harnesses" });
  assert.deepEqual(phoneScreen("/harnesses", { run: "run-2" }), { kind: "pushed", tab: null, back: "/harnesses" });
  // A peek is a pushed screen over any place, a tab's root too; its way back is the place under it.
  assert.deepEqual(phoneScreen("/", { peek: "check:a" }), { kind: "pushed", tab: null, back: "/" });
  assert.deepEqual(phoneScreen("/skills", { peek: "file:a.md" }), { kind: "pushed", tab: null, back: "/skills" });
  assert.deepEqual(phoneScreen("/skills", { peek: undefined }), { kind: "root", tab: "skills", back: "/skills" });
  // Search keeps the bottom row with no tab active.
  assert.deepEqual(phoneScreen("/search"), { kind: "search", tab: null, back: "/" });
  for (const path of ["/settings", "/import", "/create"]) assert.deepEqual(phoneScreen(path), { kind: "pushed", tab: null, back: "/" });
  assert.equal(phoneScreen("/skill").back, "/skills");
  assert.equal(phoneScreen("/graph").back, "/library");
  assert.equal(phoneScreen("/personas").back, "/settings");
  assert.equal(phoneScreen("/agents").back, "/settings");
  assert.equal(phoneScreen("/merge").back, "/import");
  // An address with no place is no tab's (contract §3: no item shows active), with a way back to the Overview.
  assert.deepEqual(phoneScreen("/nowhere"), { kind: "pushed", tab: null, back: "/" });
});

test("create: the section's own where it has one, else quick create with only rows that work", () => {
  assert.equal(ownCreate("skills", true), "skill");
  assert.equal(ownCreate("skills", false), null);
  assert.equal(ownCreate("overview", true), null);
  assert.equal(ownCreate(null, true), null);
  assert.deepEqual(createRows(false).map((r) => [r.label, r.href]), [["Import a folder", "#/import?new=1"], ["New workspace", "#/create"]]);
  assert.deepEqual(createRows(true).map((r) => r.label), ["New skill", "Import a folder", "New workspace"]);
});

test("a sideways swipe on the head steps through the workspaces, round the ends", () => {
  const all = [{ name: "a", open: false }, { name: "b", open: true }, { name: "c", open: false }];
  assert.equal(stepWorkspace(all, "next")?.name, "c");
  assert.equal(stepWorkspace(all, "previous")?.name, "a");
  assert.equal(stepWorkspace([{ name: "a", open: false }, { name: "b", open: true }], "next")?.name, "a");
  assert.equal(stepWorkspace([{ name: "a", open: true }], "next"), null);
  assert.equal(stepWorkspace([{ name: "a", open: false }], "next"), null);
});

test("each tab root's overline, with real values and nothing invented", () => {
  assert.equal(tabOverline("overview", { workspace: "Personal" }), "Personal // Overview");
  assert.equal(tabOverline("overview", {}), "Overview");
  assert.equal(tabOverline("skills", { skills: 145 }), "Skills // 145");
  assert.equal(tabOverline("skills", {}), "Skills");
  assert.equal(tabOverline("knowledge", { files: 1204 }), "Knowledge // 1,204 notes");
  assert.equal(tabOverline("harnesses", { harnesses: 9, proposed: 2 }), "Harnesses // 009 // 002 proposed");
  assert.equal(tabOverline("harnesses", { harnesses: 9, proposed: 0 }), "Harnesses // 009");
});

test("back knows what is behind the screen: a step on adds, a step back removes", () => {
  let trail: string[] = [];
  for (const href of ["/", "/search", "/settings"]) trail = nextTrail(trail, href);
  assert.deepEqual(trail, ["/", "/search", "/settings"]);
  // The same address again (a filter that didn't change it) is no step.
  assert.equal(nextTrail(trail, "/settings"), trail);
  // Back to Search: one screen fewer behind.
  trail = nextTrail(trail, "/search");
  assert.deepEqual(trail, ["/", "/search"]);
  // Opened on a pushed screen: nothing behind it.
  assert.deepEqual(nextTrail([], "/settings"), ["/settings"]);
});

test("on the place that lists the waiting thing the strip leaves it out and shows the next (Synapse 16)", async () => {
  const { stripOwn } = await import("./stripWords.ts");
  const at = (path: string, search: Record<string, unknown> = {}, asking = false) =>
    stripWords({ needs: needsYou({ ...everything, calls: [] }, stripOwn(path, search, asking)), live: [], place: "health", service });
  // Fixes lists the fix: the strip moves on to the harness change, reviewed in Harnesses.
  assert.equal(at("/health", { tab: "fixes" })!.title, "Harness research.finding v2");
  // Harnesses' Review lists its changes and Fixes is elsewhere: the fix shows.
  assert.equal(at("/harnesses", { tab: "review" })!.title, "Fix 1 issue in 1 file");
  // Upkeep lists the setup changes.
  assert.equal(stripOwn("/settings", { section: "upkeep" }).setup, true);
  // Elsewhere nothing is left out.
  assert.deepEqual(stripOwn("/library"), { calls: undefined });
  // An agent's call always shows, on its own place too; only the open Ask first layer takes it.
  const withCall = (asking: boolean) => stripWords({ needs: needsYou(everything, stripOwn("/health", { tab: "fixes" }, asking)), live: [], place: "health", service });
  assert.equal(withCall(false)!.meta, "Agent asks");
  assert.equal(withCall(true)!.meta, "Awaiting your review // 001");
});
