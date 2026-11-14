// The shell: the sidebar and its rail, the workspace menu, the keys list, the needs-you block,
// and what opens over any place (the command palette). Last in the walk: an entry that opens
// something is followed by a fresh window.
// One entry per screen or state; screens.mjs says what an entry holds and joins the places' lists.
//
// The sidebar, its rail, the menus and the keys list are desktop parts: their pictures for Sean
// are desktop only. The phone's chrome has its own entries.

import { press } from "../headless.mjs";

/** Script that waits until `test` (script text) is true, at most two seconds, and says whether it was. */
const until = (test) => `(async () => { for (let i = 0; i < 40; i++) { if (${test}) return true; await new Promise((r) => setTimeout(r, 50)); } return false; })()`;
/** Script that runs each step in turn, and throws when one finds nothing, so the entry fails instead of picturing the wrong state. */
const steps = (...all) => `(async () => { let n = 0; for (const step of [${all.map((s) => `async () => (${s})`).join(", ")}]) { n++; if (!(await step())) throw new Error("step " + n + " of this entry's open script found nothing"); } return true; })()`;

/** Focus put down, as after a pointer press: the script's press leaves a focus ring and its tooltip on the control. */
const AT_REST = `(document.activeElement?.blur(), true)`;
const SWITCHER = "[data-slot=app-frame-switcher] button";
const menuItem = (label) => `[...document.querySelectorAll("[role=menuitem]")].find((x) => x.textContent.trim().startsWith(${JSON.stringify(label)}))`;
const desktop = (screen, drawn) => ({ area: "shell", screen, only: ["desktop"], ...(drawn ? { drawn: ["desktop"] } : {}) });

export default [
  {
    name: "Command palette",
    route: "/",
    open: `document.dispatchEvent(new KeyboardEvent("keydown", { key: "k", metaKey: true, ctrlKey: true, bubbles: true }))`,
  },
  // The sidebar as drawn, on the Overview.
  { name: "Shell: sidebar", route: "/", sean: desktop("sidebar", true) },
  // What waits on you, under a place's head (it is on every screen; History has nothing else at its top).
  { name: "Shell: needs-you block", route: "/history", sean: desktop("needs-you") },
  { name: "Shell: workspace menu", route: "/", minWidth: 1024, open: steps(press(SWITCHER), until(`!!${menuItem("Imports")}`)), sean: desktop("workspace-menu") },
  {
    name: "Shell: add a workspace",
    route: "/",
    minWidth: 1024,
    open: steps(press(SWITCHER), until(`!!${menuItem("Add a workspace")}`), `(${menuItem("Add a workspace")}.click(), true)`, until(`!!${menuItem("New workspace")}`)),
    sean: desktop("add-workspace"),
  },
  { name: "Shell: sidebar collapsed", route: "/", minWidth: 1024, open: steps(press("button[aria-label='Collapse sidebar']"), until(`!!document.querySelector("[data-slot=app-frame-sidebar][data-state=rail]")`), AT_REST), sean: desktop("rail") },
  { name: "Shell: keys list", route: "/", open: steps(`(document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "?", bubbles: true })), true)`, until(`[...document.querySelectorAll("[role=dialog] h2")].some((h) => h.textContent.trim() === "Keys")`)), sean: desktop("keys") },
  // Medium width: the sidebar is its rail, and expanding it lays the full sidebar over the content as a drawer.
  {
    name: "Shell: medium drawer",
    route: "/",
    viewport: { width: 768, height: 1024 },
    open: steps(press("button[aria-label='Expand sidebar']"), until(`!!document.querySelector("[data-slot=app-frame-sidebar-drawer]")`), AT_REST),
  },
];
