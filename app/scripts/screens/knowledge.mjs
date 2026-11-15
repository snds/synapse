// Knowledge: the views (List: Needs a fix, then Recent; Folders) beside the note, pushed on a phone.
// One entry per screen or state; screens.mjs says what an entry holds and joins the places' lists.

/** Script that waits until `test` (script text) is true, at most three seconds, and says whether it was. */
const until = (test) => `(async () => { for (let i = 0; i < 60; i++) { if (${test}) return true; await new Promise((r) => setTimeout(r, 50)); } return false; })()`;
const steps = (...all) => `(async () => { let n = 0; for (const step of [${all.map((s) => `async () => (${s})`).join(", ")}]) { n++; if (!(await step())) throw new Error("step " + n + " of this entry's open script found nothing"); } return true; })()`;
/** The note's Outline flyout on a desktop (the row's text button), its one sheet on a phone ("Outline and details"). */
const OPEN_OUTLINE = `(() => { const b = [...document.querySelectorAll("[data-slot=note-flyouts] button")].find((x) => x.offsetParent !== null && x.textContent.trim().startsWith("Outline")) ?? document.querySelector("button[aria-label='Outline and details']"); if (!b) return false; b.click(); return true; })()`;
const AT_REST = `(async () => { await new Promise((r) => setTimeout(r, 400)); document.activeElement?.blur(); return true; })()`;
const NOTE = "/library?file=03-skills%2Fuid-color-for-ui%2FSKILL.md";

export default [
  // The drawn List view (Mobile / 08, Desktop / 06): Needs a fix, then Recent; beside it on a
  // desktop the first note that needs a fix, open.
  { name: "Library", route: "/library", sean: { area: "knowledge", screen: "list", drawn: ["phone", "desktop"] } },
  { name: "Knowledge: folders", route: "/library?view=folders", sean: { area: "knowledge", screen: "folders" } },
  // The note (Mobile / 09, Desktop / 06; third pass): the drawn read view, its flyouts, its links.
  { name: "Library: a file open", route: NOTE, sean: { area: "knowledge", screen: "note", drawn: ["phone", "desktop"] } },
  { name: "Library: a link to a heading", route: `${NOTE}&item=contrast` },
  { name: "Knowledge: a note's outline", route: NOTE, open: steps(OPEN_OUTLINE, until(`!!document.querySelector("[role=dialog]")`), AT_REST), sean: { area: "knowledge", screen: "note-outline" } },
  // Focus: the list hidden, the outline always in view beside the text (Y-12). It needs the open sidebar's width.
  { name: "Knowledge: a note in focus", route: `${NOTE}&focus=1`, minWidth: 1024, sean: { area: "knowledge", screen: "note-focus", only: ["desktop"] } },
];
