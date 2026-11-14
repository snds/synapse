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

export default [
  // The list in its groups, with the first row's detail beside it on a desktop (Mobile / 03, Desktop / 03).
  { name: "Health: issues", route: "/health", sean: sean("list", { drawn: BOTH }) },
  // One check open: beside the list on a desktop, a pushed screen below that.
  { name: "Health: an issue's sheet", route: issue("frontmatter.portable:07-projects/18-bootstrap-generator/SPEC.md"), open: until(detailTitled("Frontmatter values YAML readers read differently")) },
  // A check an agent can fix, as the drawn detail has it: the facts, the suggested fix, "Fix with Claude Code" (Mobile / 04, Desktop / 03).
  { name: "Checks: a check open", route: "/health?check=facts.markers", open: until(detailTitled("Line 12: a fact marker that doesn't close.")), sean: sean("detail", { drawn: BOTH }) },
  // A link to one issue of a check that holds three: its check opens and the issue's row is ringed, then the ring fades.
  { name: "Checks: an issue link", route: issue("skills.description-length:03-skills/example-d/SKILL.md"), open: steps(until(`!!document.querySelector('[data-item="skills.description-length:03-skills/example-d/SKILL.md"]')`), RING_GONE) },
  { name: "Checks: upkeep", route: "/health?show=upkeep", open: until(`!!document.querySelector("ul[aria-label=Upkeep]")`), sean: sean("upkeep") },
  { name: "Checks: migration", route: "/health?show=migration", open: until(`!!document.querySelector("ul[aria-label='Waits on the migration']")`), sean: sean("migration") },
  // Focus: the list hidden, the detail with the room. Only beside a list is there a list to hide.
  { name: "Checks: focus", route: "/health?check=skills.description-length&focus=1", minWidth: 1024, open: until(`!!document.querySelector("button[aria-pressed=true]")`), sean: sean("focus", { only: ["desktop"] }) },
  // A check opened from another place lies over it as a peek; on a phone it is a pushed screen.
  { name: "Checks: a peek over Overview", route: "/?peek=" + encodeURIComponent("check:links.resolve:06-context/memory/decision-3.md"), open: until(PEEK), sean: sean("peek") },
  { name: "Health: a waiting fix's sheet", route: "/health?tab=fixes&fix=001-fix-1-issue-in-1-file" },
  { name: "Health: tools", route: "/health?tab=tools" },
  { name: "Health: a tool run's sheet", route: "/health?tab=tools&run=run-2" },
  // The scorecards live on Imports now: the old address lands on its Scorecards section.
  { name: "Health: create and import", route: "/health?tab=scores", open: until(`location.hash.startsWith("#/import") && !!document.querySelector("[data-item=scorecards]")`) },
  { name: "Health: waiting fixes", route: "/health?tab=fixes" },
];
