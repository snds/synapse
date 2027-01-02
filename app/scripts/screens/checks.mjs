// Checks (Health until 2026-11): its views, what opens beside the list, and what opens over
// another place. The names that say "Health" are kept from before the redesign, so before and
// after pair up by file name (screens.mjs).
// One entry per screen or state; screens.mjs says what an entry holds and joins the places' lists.

/** Script that waits until `test` (script text) is true, at most three seconds, and says whether it was. */
const until = (test) => `(async () => { for (let i = 0; i < 60; i++) { if (${test}) return true; await new Promise((r) => setTimeout(r, 50)); } return false; })()`;
/** Script that runs each step in turn, and throws when one finds nothing, so the entry fails instead of picturing the wrong state. */
const steps = (...all) => `(async () => { let n = 0; for (const step of [${all.map((s) => `async () => (${s})`).join(", ")}]) { n++; if (!(await step())) throw new Error("step " + n + " of this entry's open script found nothing"); } return true; })()`;

const issue = (id) => `/health?issue=${encodeURIComponent(id)}`;
const sean = (screen, extra = {}) => ({ area: "checks", screen, ...extra });
const BOTH = ["phone", "desktop"];

/** The detail's head says this title: the detail is the one the address names. */
const detailTitled = (title) => `[...document.querySelectorAll("[data-slot=app-frame-detail] [data-slot=page-head-title]")].some((h) => h.textContent.trim() === ${JSON.stringify(title)})`;
/** A peek is on show. */
const PEEK = `!!document.querySelector("[data-slot=app-frame-peek]")`;
/** The arrival ring has faded, so two pictures of one state match. */
const RING_GONE = `(async () => { for (let i = 0; i < 80; i++) { if (!document.querySelector("[data-arrived]")) return true; await new Promise((r) => setTimeout(r, 50)); } return true; })()`;

/** The case's sample is in place: the list or its state is drawn (the head's title shows). */
const HEAD = `!!document.querySelector("main [data-slot=page-head-title]")`;
/** A list state is on show: Skeleton rows, an empty state, or a banner. */
const SKELETONS = `document.querySelectorAll("main [data-slot=skeleton][data-variant=row]").length > 0`;
const EMPTY = (title) => `[...document.querySelectorAll("main [data-slot=empty] *")].some((e) => e.children.length === 0 && e.textContent.trim() === ${JSON.stringify(title)})`;
const BANNER = `!!document.querySelector("main [data-slot=banner][role=alert]")`;
/** Reads the workspace again, as when the service says it changed (mock/cases.ts, `reread`). */
const REREAD = `(window.syDev.reread("overview").catch(() => {}), true)`;

/**
 * A finger's swipe on the row with this title, by pointer events: down, a move of `dx` px in steps, then up. `fromX` is where it starts (a right
 * swipe starts clear of the 24 px back edge). True once the row has come to rest.
 */
const swipe = (title, dx, fromX) => `(async () => {
  const el = [...document.querySelectorAll("[data-slot=swipe-row-content]")].find((x) => x.textContent.includes(${JSON.stringify(title)}));
  if (!el) return false;
  el.scrollIntoView({ block: "center" });
  await new Promise((r) => setTimeout(r, 100));
  const r = el.getBoundingClientRect();
  const x0 = ${fromX === undefined ? "r.x + r.width * 0.8" : fromX}, y = r.y + r.height / 2;
  const at = (x) => ({ bubbles: true, cancelable: true, pointerId: 11, pointerType: "touch", isPrimary: true, clientX: x, clientY: y, button: 0 });
  el.dispatchEvent(new PointerEvent("pointerdown", { ...at(x0), buttons: 1 }));
  for (let i = 1; i <= 12; i++) {
    el.dispatchEvent(new PointerEvent("pointermove", { ...at(x0 + (${dx} * i) / 12), buttons: 1 }));
    await new Promise((r) => setTimeout(r, 16));
  }
  el.dispatchEvent(new PointerEvent("pointerup", { ...at(x0 + ${dx}), buttons: 0 }));
  await new Promise((r) => setTimeout(r, 500));
  return true;
})()`;
const OPEN_ON = (title, side) => `[...document.querySelectorAll("[data-slot=swipe-row][data-open=${side}]")].some((x) => x.textContent.includes(${JSON.stringify(title)}))`;
/** Shift+F10 on the row with this title: its menu opens, as from the Menu key or a right click. */
const SHIFT_F10 = (title) => `(() => { const m = [...document.querySelectorAll("[data-slot=list-row]")].find((x) => x.textContent.includes(${JSON.stringify(title)}))?.querySelector("[data-slot=list-row-main]"); if (!m) return false; m.focus(); m.dispatchEvent(new KeyboardEvent("keydown", { key: "F10", shiftKey: true, bubbles: true, cancelable: true })); return true; })()`;
const MENU_OPEN = `[...document.querySelectorAll("[role=menu] [role=menuitem]")].some((i) => i.textContent.trim() === "Copy link")`;
const PHONE = 599;
/** A row an agent fixes, and one the app fixes by itself. */
const AGENT_ROW = "3 skill descriptions are too long", APP_ROW = "Project frontmatter has incorrect formatting";

const fixes = (screen, extra = {}) => ({ area: "fixes", screen, ...extra });
/** The change has been read: a diff block or its file rows are drawn. */
const DIFF = `(!!document.querySelector("main [data-slot=diff-block]") || !!document.querySelector("ul[aria-label='Files in this change'] li"))`;
/** A button on show, by its words or its name (a phone's float button). */
const HAS_BUTTON = (words) => `[...document.querySelectorAll("button")].some((b) => b.offsetParent !== null && (b.getAttribute("aria-label") === ${JSON.stringify(words)} || b.textContent.trim() === ${JSON.stringify(words)}))`;
/** Presses the button on show with these words or this name. */
const PRESS = (words) => `(() => { const b = [...document.querySelectorAll("button")].find((b) => b.offsetParent !== null && (b.getAttribute("aria-label") === ${JSON.stringify(words)} || b.textContent.trim() === ${JSON.stringify(words)})); if (!b) return false; b.click(); return true; })()`;

export default [
  // One plain list, worst first, with the first row's detail beside it on a desktop (Mobile / 03, Desktop / 03).
  { name: "Health: issues", route: "/health", sean: sean("list", { drawn: BOTH }) },
  // One check open: beside the list on a desktop, a pushed screen below that.
  { name: "Health: an issue's sheet", route: issue("frontmatter.portable:07-projects/18-bootstrap-generator/SPEC.md"), open: until(detailTitled("Project frontmatter has incorrect formatting")) },
  // A check an agent can fix, as the drawn detail has it: what is wrong, the fix, and "Leave it for now" (design decision 2).
  { name: "Checks: a check open", route: "/health?check=facts.markers", open: until(detailTitled("A broken marker in your project notes")), sean: sean("detail", { drawn: BOTH }) },
  // The editor guard: one editor's changes with its answers, then two editors, each with its own.
  { name: "Checks: an editor's changes", route: "/health?check=editors.changed", sample: "editors:one", open: until(`!!document.querySelector("ul[aria-label='What broke'] li")`) },
  { name: "Checks: two editors' changes", route: "/health?check=editors.changed", sample: "editors:two", open: until(`document.querySelectorAll("ul[aria-label='What broke']").length === 2`) },
  // A link to one issue of a check that holds three: its check opens and the issue's row is ringed, then the ring fades.
  { name: "Checks: an issue link", route: issue("skills.description-length:03-skills/example-d/SKILL.md"), open: steps(until(`!!document.querySelector('[data-item="skills.description-length:03-skills/example-d/SKILL.md"]')`), RING_GONE) },
  { name: "Checks: upkeep", route: "/health?show=upkeep", open: until(`!!document.querySelector("ul[aria-label=Upkeep]")`), sean: sean("upkeep") },
  { name: "Checks: migration", route: "/health?show=migration", open: until(`!!document.querySelector("ul[aria-label=Migration]")`), sean: sean("migration") },
  // What you left for later, each with the day it comes back; and the day being picked.
  { name: "Checks: left for later", route: "/health?show=left", sample: "checks:left", open: until(HAS_BUTTON("Bring back: A link that goes nowhere") + " || innerWidth < 600 && " + `!!document.querySelector("ul[aria-label='Left for later'] li")`), sean: sean("left") },
  { name: "Checks: leave it until", route: "/health?check=links.resolve", minWidth: 600, open: steps(until(HAS_BUTTON("Pick a date")), PRESS("Pick a date"), until(`!!document.querySelector("[role=dialog] input[type=date]")`)), sean: sean("leave", { only: ["desktop"] }) },
  // The filter, and who fixes what behind "Fix 3".
  { name: "Checks: filter", route: "/health", open: steps(until(HEAD), PRESS("Filter"), until(`document.body.textContent.includes("Severity")`)), sean: sean("filter") },
  { name: "Checks: fix them all", route: "/health", open: steps(until(HEAD), PRESS("Fix 3"), until(`document.body.textContent.includes("Claude Code fixes")`)), sean: sean("fix-menu") },
  // Focus: the list hidden, the detail with the room. Only beside a list is there a list to hide.
  { name: "Checks: focus", route: "/health?check=skills.description-length&focus=1", minWidth: 1024, open: until(`!!document.querySelector("button[aria-pressed=true]")`), sean: sean("focus", { only: ["desktop"] }) },
  // A check opened from another place lies over it as a peek; on a phone it is a pushed screen.
  { name: "Checks: a peek over Overview", route: "/?peek=" + encodeURIComponent("check:links.resolve:06-context/memory/decision-3.md"), open: until(PEEK), sean: sean("peek") },
  // The list while the workspace is first read (States / 04): the real head, Skeleton rows, and
  // "Checking // {workspace}" in the status line or the strip. No count and no progress invented.
  { name: "Checks: loading", route: "/health", sample: "loading", open: until(SKELETONS), sean: sean("loading", { drawn: ["phone"] }) },
  // Nothing fails: CHECKS // 000, when it was checked, and Check again.
  { name: "Checks: nothing failing", route: "/health", sample: "checks:none", open: until(EMPTY("Nothing is failing.")), sean: sean("nothing-failing") },
  // The read failed and a list is held: the list stays, under a critical banner with Try again.
  { name: "Checks: a failed read", route: "/health", sample: "checks:stale", open: steps(until(HEAD), REREAD, until(BANNER)), sean: sean("failed-read") },
  // The read failed and nothing is held: the critical empty state with Try again.
  { name: "Checks: a failed read with nothing to show", route: "/health", sample: "failed:overview", open: until(EMPTY("Couldn't read the workspace.")), sean: sean("failed-read-empty") },
  // One check over 500 files: one row; its detail shows the first five files, then the rest.
  { name: "Checks: 500 files", route: "/health?check=frontmatter.portable", sample: "checks:500-files", open: until(`!!document.querySelector("ul[aria-label=Files]")`), sean: sean("500-files") },
  // The severity filter on: a removable chip over the list, the list narrowed to one level.
  { name: "Checks: severity filter", route: "/health?severity=high", open: until(`!!document.querySelector("button[aria-label='Clear severity filter']")`), sean: sean("severity") },
  { name: "Checks: no match at this level", route: "/health?severity=low", open: until(EMPTY("Nothing at this level.")), sean: sean("no-match") },
  // A left swipe on an agent's row reveals Agent, outermost and primary (States / 01, row 1).
  { name: "Checks: phone swipe", route: "/health", maxWidth: PHONE, open: steps(until(HEAD), swipe(AGENT_ROW, -110), until(OPEN_ON(AGENT_ROW, "trailing"))), sean: sean("swipe", { only: ["phone"], drawn: ["phone"] }) },
  // A right swipe, started clear of the back edge, reveals Open (States / 01, row 2).
  { name: "Checks: phone swipe right", route: "/health", maxWidth: PHONE, open: steps(until(HEAD), swipe(APP_ROW, 110, 48), until(OPEN_ON(APP_ROW, "leading"))), sean: sean("swipe-open", { only: ["phone"], drawn: ["phone"] }) },
  // The row's menu by Shift+F10: the same actions as its swipes, then Copy link.
  { name: "Checks: row overflow", route: "/health", open: steps(until(HEAD), SHIFT_F10(AGENT_ROW), until(MENU_OPEN)), sean: sean("row-overflow", { only: ["desktop"] }) },
  // A fix open in the review pattern (Y-09): what it does, its state, the change, Approve and Reject.
  { name: "Health: a waiting fix's sheet", route: "/health?tab=fixes&fix=001-fix-1-issue-in-1-file", open: until(detailTitled("Fix 1 issue in 1 file") + " && " + DIFF), sean: fixes("detail") },
  { name: "Health: tools", route: "/health?tab=tools" },
  { name: "Health: a tool run's sheet", route: "/health?tab=tools&run=run-2" },
  // Findings and the weekly digest (Stage L L7.2; SY-50, SY-55).
  { name: "Health: findings", route: "/health?tab=findings", open: until(`!!document.querySelector("ul[aria-label='Live findings'] li")`) },
  { name: "Health: findings, nothing found", route: "/health?tab=findings", sample: "findings:none", open: until(EMPTY("Nothing found.")) },
  { name: "Health: weekly digest", route: "/health?tab=digest", open: until(`!!document.querySelector("ol[aria-label='What changed'] li")`) },
  // Course corrections (Stage L L3.7; SY-51, with SY-11's record beside the log).
  { name: "Health: course corrections", route: "/health?tab=corrections", open: until(`!!document.querySelector("section[aria-label=\\"The correction's record\\"]")`) },
  { name: "Health: course corrections, none yet", route: "/health?tab=corrections", sample: "corrections:none", open: until(EMPTY("No corrections yet.")) },
  // Proposals and "make this a skill" (Stage L L7.3; SY-52): the needs-you block, the evidence and the loop's lists.
  { name: "Health: proposals, make this a skill", route: "/health?tab=proposals&offer=ms-1a2b3c4d5e6f7a8b", open: until(`!!document.querySelector("[data-slot=needs-you]") && !!document.querySelector("table[aria-label='Sessions with the same steps'] tbody tr")`) },
  { name: "Health: proposals list", route: "/health?tab=proposals", open: until(`!!document.querySelector("ul[aria-label='To review'] li")`) },
  // The clean-up scan (Stage L L6.10; SY-53): the result, the groups ticked by default, the open group's items.
  { name: "Health: clean-up scan", route: "/health?tab=cleanup", open: until(`!!document.querySelector("ul[aria-label='What it found'] li") && !!document.querySelector("section[aria-label='The result'] button")`) },
  { name: "Health: clean-up scan, nothing found", route: "/health?tab=cleanup", sample: "cleanup:none", open: until(EMPTY("Nothing to clean up.")) },
  // The scorecards live on Imports now: the old address lands on its Scorecards section.
  { name: "Health: create and import", route: "/health?tab=scores", open: until(`location.hash.startsWith("#/import") && !!document.querySelector("[data-item=scorecards]")`) },
  // Fixes (Y-09): the chips, the waiting fixes first, the first one open beside the list on a desktop.
  { name: "Health: waiting fixes", route: "/health?tab=fixes", open: until(`!!document.querySelector("ul[aria-label=Fixes] li")`), sean: fixes("list") },
  // Reject asks first: the question, focus on Cancel. Nothing is rejected (a sheet on a phone).
  { name: "Fixes: reject asks first", route: "/health?tab=fixes&fix=001-fix-1-issue-in-1-file", open: steps(until(DIFF), PRESS("Reject"), until(`[...document.querySelectorAll("[role=dialog], [role=alertdialog]")].some((d) => d.textContent.includes("Reject this fix?"))`)), sean: fixes("reject-confirm") },
  // An applied fix: its state, and one secondary Undo.
  { name: "Fixes: applied", route: "/health?tab=fixes&fix=001-fix-1-issue-in-1-file", sample: "fixes:applied", open: until(`${HAS_BUTTON("Undo")} && ${DIFF}`), sean: fixes("applied") },
  // Nothing waits: FIXES // 000.
  { name: "Fixes: nothing waiting", route: "/health?tab=fixes", sample: "fixes:none", open: until(EMPTY("No fixes to review.")), sean: fixes("nothing-waiting") },
];
