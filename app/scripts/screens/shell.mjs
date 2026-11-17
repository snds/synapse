// The shell: the sidebar and its rail, the workspace menu, the keys list, the needs-you block,
// and what opens over any place (the command palette). Last in the walk: an entry that opens
// something is followed by a fresh window.
// One entry per screen or state; screens.mjs says what an entry holds and joins the places' lists.
//
// The sidebar, its rail, the menus and the keys list are desktop parts: their pictures for Sean
// are desktop only. The phone's chrome has its own entries, at the end: each exists only under
// 600 px (`maxWidth`), so a wider run leaves them out, and its pictures for Sean are phone only.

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

// The phone's chrome (src/shell/phone/).
const PHONE = 599;
const phone = (screen, drawn) => ({ area: "shell", screen, only: ["phone"], ...(drawn ? { drawn: ["phone"] } : {}) });
/** The column the frame scrolls on a phone: the page's one scroller. */
const SCROLLER = `document.querySelector("main [data-slot=app-frame-column]")`;
/** The column on show that scrolls: a page's column, or a list's or a pushed detail's. */
const SCROLLING = `[...document.querySelectorAll("main [data-slot=app-frame-column], main [data-slot=app-frame-list], main [data-slot=app-frame-detail]")].find((e) => e.offsetParent !== null && e.scrollHeight > e.clientHeight)`;
const SCROLLED = `!!document.querySelector("[data-slot=app-frame-top-row][data-minimized]")`;
/** As AT_REST, once a sheet has taken focus for itself (it does so a moment after it opens). */
const SHEET_AT_REST = `(async () => { await new Promise((r) => setTimeout(r, 500)); document.activeElement?.blur(); return true; })()`;
const sheetTitled = (title) => `[...document.querySelectorAll("[data-slot=sheet-title]")].some((t) => t.textContent.trim() === ${JSON.stringify(title)})`;
/**
 * A long press on the create button, by pointer events, as a finger makes one: down, held past
 * the half second, then lifted. Nothing is clicked.
 */
const LONG_PRESS_CREATE = `(async () => {
  const b = document.querySelector("button[aria-label='Create']");
  if (!b) return false;
  const r = b.getBoundingClientRect();
  const at = { bubbles: true, cancelable: true, pointerId: 7, pointerType: "touch", isPrimary: true, clientX: r.x + r.width / 2, clientY: r.y + r.height / 2, button: 0 };
  b.dispatchEvent(new PointerEvent("pointerdown", { ...at, buttons: 1 }));
  await new Promise((done) => setTimeout(done, 800));
  b.dispatchEvent(new PointerEvent("pointerup", { ...at, buttons: 0 }));
  return true;
})()`;

export default [
  {
    name: "Command palette",
    route: "/",
    open: `document.dispatchEvent(new KeyboardEvent("keydown", { key: "k", metaKey: true, ctrlKey: true, bubbles: true }))`,
  },
  // The sidebar as drawn, on the Overview.
  { name: "Shell: sidebar", route: "/", sean: desktop("sidebar", true) },
  // What waits on you (Synapse 4, cross-app §2 as amended): what can wait shows its block on the
  // Overview only; on every other place it is a count in the needs-you tone beside the place that
  // lists it (the sample's fixes beside Checks, its harness change beside Harnesses). History has
  // nothing else at its top, so it shows the block's absence and the counts. An agent's call shows
  // the block everywhere: the Ask first interruption pictures that.
  { name: "Shell: needs-you block", route: "/", sean: desktop("needs-you") },
  {
    name: "Shell: needs-you counts",
    route: "/history",
    minWidth: 1024,
    open: until(`!document.querySelector("main [data-slot=needs-you]") && [...document.querySelectorAll("[data-slot=app-frame-sidebar] a")].some((a) => /to review|waiting on you/.test(a.getAttribute("aria-label") ?? a.textContent))`),
    sean: desktop("needs-you-counts"),
  },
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
  // The phone's chrome once the page has scrolled (States / 02): the small centred title, the
  // wordmark gone, the tab bar shrunk to the active tab, the strip in the bottom row with its tone kept.
  {
    name: "Phone: scrolled",
    route: "/",
    maxWidth: PHONE,
    open: steps(`(${SCROLLER}?.scrollTo({ top: 400 }), !!${SCROLLER})`, until(SCROLLED)),
    sean: phone("scrolled", true),
  },
  // Quick create (States / 03), opened by a long press: the menu over the menu scrim, the create button a primary close.
  {
    name: "Phone: quick create",
    route: "/",
    maxWidth: PHONE,
    open: steps(LONG_PRESS_CREATE, until(`[...document.querySelectorAll("[role=menuitem]")].some((x) => x.textContent.trim() === "Import a folder")`), AT_REST),
    sean: phone("quick-create", true),
  },
  // The switch sheet (Mobile / 14), from the page head, which is one button on a tab's root.
  {
    name: "Phone: switch sheet",
    route: "/",
    maxWidth: PHONE,
    open: steps(press("[data-slot=page-head-switcher]"), until(sheetTitled("Switch workspace")), SHEET_AT_REST),
    sean: phone("switch-sheet", true),
  },
  {
    name: "Phone: add a workspace",
    route: "/",
    maxWidth: PHONE,
    open: steps(
      press("[data-slot=page-head-switcher]"),
      until(sheetTitled("Switch workspace")),
      `(() => { const b = [...document.querySelectorAll("[data-slot=sheet-content] button")].find((x) => x.textContent.trim().startsWith("Add a workspace")); if (!b) return false; b.click(); return true; })()`,
      until(sheetTitled("Add a workspace")),
      SHEET_AT_REST,
    ),
    sean: phone("add-workspace-sheet"),
  },
  // A toast on a phone while the needs-you strip shows (Synapse 10, Unicron C6): it stacks 8 above
  // the strip, never under the top row. Saving a setting gives the toast: the name is changed to
  // "Sam Sample" and Return saves it (the sample's settings live in this window only).
  {
    name: "Phone: a toast above the strip",
    route: "/settings?section=profile",
    maxWidth: PHONE,
    open: steps(
      until(`!!document.getElementById("profile-name") && !!document.querySelector("[data-slot=accessory-open]")`),
      `(() => { const i = document.getElementById("profile-name"); const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set; set.call(i, "Sam Sample"); i.dispatchEvent(new Event("input", { bubbles: true })); return true; })()`,
      `(() => { document.getElementById("profile-name").dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })); return true; })()`,
      until(`[...document.querySelectorAll("[data-sonner-toast]")].some((t) => t.textContent.includes("Saved"))`),
      AT_REST,
    ),
    sean: phone("toast-above-strip"),
  },
  // The Now sheet: a press on the strip's text.
  {
    name: "Phone: Now sheet",
    route: "/",
    maxWidth: PHONE,
    open: steps(press("[data-slot=accessory-open]"), until(sheetTitled("What needs you")), SHEET_AT_REST),
    sean: phone("now-sheet"),
  },
  // A second tap on the active tab: from scrolled History, a hub of the Overview tab, where
  // Overview is the active tab, back to that tab's root, at the top. The entry fails unless the
  // address is the root, the scroller is at 0 and the chrome is no longer in its scrolled form. (It
  // started from Checks until slice F5 made Checks a pushed screen, then from a project until the
  // third pass made an open project a pushed screen too (Y-17); History's merged list scrolls.)
  {
    name: "Phone: second tap on the active tab",
    route: "/history",
    maxWidth: PHONE,
    open: steps(
      `(${SCROLLING}?.scrollTo({ top: 400 }), !!${SCROLLING})`,
      until(SCROLLED),
      press("[data-slot=tab-bar-item][aria-current]"),
      // The Overview's column is drawn a moment after the address changes: until then this reads false.
      until(`location.hash.replace(/^#/, "").split("?")[0] === "/" && ${SCROLLER}?.scrollTop === 0 && !${SCROLLED}`),
    ),
  },
  // The chat panel (SY-02, L1.3), opened with ⌘J on a skill: scoped to it, asked for a change,
  // and followed until the sample run leaves its proposal card. Desktop: the panel is a column there.
  {
    name: "Chat: scoped to a skill",
    route: "/skills?skill=03-skills%2Fuid-color-for-ui%2FSKILL.md",
    minWidth: 1024,
    open: steps(
      `(document.dispatchEvent(new KeyboardEvent("keydown", { key: "j", metaKey: true, ctrlKey: true, bubbles: true })), true)`,
      until(`document.querySelector("[data-slot=chat-panel] textarea")`),
      `(() => { const t = document.querySelector("[data-slot=chat-panel] textarea"); Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value").set.call(t, "Make its description shorter"); t.dispatchEvent(new Event("input", { bubbles: true })); return true; })()`,
      `(async () => { await new Promise((r) => setTimeout(r, 100)); const b = [...document.querySelectorAll("[data-slot=chat-panel] form button")].pop(); b?.click(); return !!b; })()`,
      `(async () => { for (let i = 0; i < 120; i++) { if ([...document.querySelectorAll("[data-slot=chat-panel] button")].some((b) => b.textContent.trim() === "Review proposal")) return true; await new Promise((r) => setTimeout(r, 50)); } return false; })()`,
      AT_REST,
    ),
    sean: desktop("chat", true),
  },
];
