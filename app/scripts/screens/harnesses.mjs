// Harnesses: its views, and what opens over each.
// One entry per screen or state; screens.mjs says what an entry holds and joins the places' lists.

/** Script that waits until `test` (script text) is true, at most three seconds, and says whether it was. */
const until = (test) => `(async () => { for (let i = 0; i < 60; i++) { if (${test}) return true; await new Promise((r) => setTimeout(r, 50)); } return false; })()`;
/** Script that runs each step in turn, and throws when one finds nothing, so the entry fails instead of picturing the wrong state. */
const steps = (...all) => `(async () => { let n = 0; for (const step of [${all.map((s) => `async () => (${s})`).join(", ")}]) { n++; if (!(await step())) throw new Error("step " + n + " of this entry's open script found nothing"); } return true; })()`;

const review = (screen, extra = {}) => ({ area: "harness-review", screen, ...extra });
const BOTH = ["phone", "desktop"];
const PHONE = 599;
const CHANGE = "002-harness-research-finding-v2";
const ROUTE = `/harnesses?tab=review&proposal=${CHANGE}`;
/** The open change's head says its title. */
const TITLED = `[...document.querySelectorAll("[data-slot=app-frame-detail] [data-slot=page-head-title]")].some((h) => h.textContent.trim().startsWith("Harness research.finding v2"))`;
/** The change has been read: a diff block or its file rows are drawn. */
const DIFF = `(!!document.querySelector("main [data-slot=diff-block]") || !!document.querySelector("ul[aria-label='Files in this change'] li"))`;
/** Presses the button on show with these words or this name (a phone's float button). */
const PRESS = (words) => `(() => { const b = [...document.querySelectorAll("button")].find((b) => b.offsetParent !== null && (b.getAttribute("aria-label") === ${JSON.stringify(words)} || b.textContent.trim() === ${JSON.stringify(words)})); if (!b) return false; b.click(); return true; })()`;

export default [
  // The catalog (Stage L L4.1, SY-40): every harness by kind, with what it controls, gates and relies on.
  { name: "Harnesses", route: "/harnesses", sean: { area: "harnesses", screen: "list", drawn: BOTH } },
  // The catalog filtered to one kind.
  { name: "Harnesses: one kind", route: "/harnesses?show=role" },
  // One harness opened from the catalog: where it comes from, its state, and what it can block.
  { name: "Harnesses: a harness's sheet", route: "/harnesses?harness=visual-qa.literal", sean: { area: "harnesses", screen: "detail", drawn: ["desktop"] } },
  // A muted source's harness the app hasn't read yet: listed with why.
  { name: "Harnesses: a source's harness it can't read", route: "/harnesses?harness=qa.close-out&from=design-kit" },
  // The sample's run that waits for a person's call (src/mock/harnesses.ts). Until 2026-11-13 this
  // named a run the sample no longer has, so the screen was Harnesses with nothing open.
  { name: "Harnesses: a run waiting for a person", route: "/harnesses?run=run-c517c0ba11a5a24b" },
  { name: "Harnesses: recent runs", route: "/harnesses?tab=runs" },
  { name: "Harnesses: checks", route: "/harnesses?tab=checks" },
  { name: "Harnesses: gates", route: "/harnesses?tab=gates" },
  // A harness's diagram, design view (Stage L L4.3, SY-41): reads, steps, gates and tools, with
  // the legend; its read groups start closed. The second has one node chosen, its edges pulsing.
  { name: "Harnesses: a harness's diagram", route: "/harnesses?tab=diagram&harness=design-system.component-spec", open: until(`!!document.querySelector("[data-node='step:work']")`) },
  // The last-run view (Stage L L4.4, SY-42): the sample's last run of research.finding, every gate
  // passed and the judged one skipped, its events beside the canvas; then the older run Synapse's
  // write pause stopped at the work step.
  { name: "Harnesses: a harness's last run", route: "/harnesses?tab=diagram&harness=research.finding&view=last-run", open: until(`!!document.querySelector("[data-node='gate:c1'][data-run='ran']")`) },
  { name: "Harnesses: a run stopped by a write pause", route: "/harnesses?tab=diagram&harness=research.finding&view=last-run&run=run-0b7a3c9de4f21865", open: until(`!!document.querySelector("[data-node='step:work'][data-run='blocked']")`) },
  { name: "Harnesses: a diagram node chosen", route: "/harnesses?tab=diagram&harness=research.finding", open: steps(until(`!!document.querySelector("[data-node='step:self-check']")`), `(() => { document.querySelector("[data-node='step:self-check']").click(); return true; })()`) },
  // The drawn Review (Desktop / 02, Mobile / 02; Y-09): the proposed changes, one open with why,
  // the run that filed it held, the change, Approve and Reject.
  { name: "Harnesses: a harness change to review", route: ROUTE, open: until(`${TITLED} && ${DIFF}`), sean: review("detail", { drawn: BOTH }) },
  // The list alone, its first proposed change chosen beside it on a desktop.
  { name: "Harnesses: the review list", route: "/harnesses?tab=review", open: until(`!!document.querySelector("ul[aria-label='Proposed harness changes'] li")`) },
  // On a phone a file row pushes its diff (not drawn); on a desktop the diff is inline.
  { name: "Harnesses: a file's diff", route: ROUTE, maxWidth: PHONE, open: steps(until(DIFF), `(() => { const r = document.querySelector("ul[aria-label='Files in this change'] [data-slot=list-row-main]"); if (!r) return false; r.click(); return true; })()`, until(`!!document.querySelector("[data-slot=app-frame-peek] [data-slot=diff-block]")`)), sean: review("file-diff", { only: ["phone"] }) },
  // Seven files, the first 130 lines: the file list first, then 80 lines and "Show 50 more lines".
  { name: "Harnesses: a long diff", route: ROUTE, sample: "review:long", minWidth: 600, open: until(`[...document.querySelectorAll("main button")].some((b) => /^Show \\d+ more lines?$/.test(b.textContent.trim()))`) },
  // Approve refused: a file changed since the draft. A critical banner at the top; nothing was written.
  { name: "Harnesses: changed since the draft (sample case)", route: ROUTE, sample: "review:changed", open: steps(until(DIFF), PRESS("Approve"), until(`!!document.querySelector("main [data-slot=banner][role=alert]")`)), sean: review("changed-since-draft") },
];
