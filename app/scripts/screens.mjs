// The app's screens, as a headless browser reaches them: one list for the accessibility gate
// (a11y.mjs) and the screenshots (shots.mjs). A new screen, or a new state that opens over one,
// goes into its place's file under screens/ once and gets both. This file only joins those
// files, in a fixed order, so adding a screen never means editing it.
//
// An entry:
//   name    what the screen is called: its line in the gate's report and its picture's file name.
//           A screen keeps its name when it changes, so before and after pair up.
//   route   the hash address.
//   open    script that runs once the screen has loaded, to open something an address can't
//           (the command palette). headless.mjs has `press` and `has` to write it with.
//   minWidth  the narrowest window the state exists in (1024: it needs the open sidebar). A run at
//           a narrower size leaves the entry out.
//   maxWidth  the widest window the state exists in (599: it is part of the phone's chrome). A run
//           at a wider size leaves the entry out.
//   viewport  { width, height }: the screen only exists at another size than the run's (the
//           medium width's drawer). The window takes that size for this entry and goes back after.
//   sample  a sample case (src/mock/cases.ts) set while the screen is on show and cleared after:
//           "loading", "failed", or one of a lane's own.
//   sean    { area, screen, drawn, only }: the screen is one Sean is sent pictures of
//           (`shots --sean`), saved as <area>--<screen>__<phone|desktop>__<graphite|stone>.png.
//           `drawn` lists the sizes Figma draws it at (those go to drawn/, the rest to undrawn/).
//           `only` narrows the sizes pictured: ["phone"] or ["desktop"].
//           `pending: true` says the screen isn't rebuilt to the design yet: `shots --sean` leaves
//           it out, and the accessibility gate's touch-target check only lists it. The lane that
//           rebuilds the screen removes the word.

import { has, press } from "./headless.mjs";
import agents from "./screens/agents.mjs";
import checks from "./screens/checks.mjs";
import coordination from "./screens/coordination.mjs";
import graph from "./screens/graph.mjs";
import harnesses from "./screens/harnesses.mjs";
import history from "./screens/history.mjs";
import devices from "./screens/devices.mjs";
import knowledge from "./screens/knowledge.mjs";
import overview from "./screens/overview.mjs";
import projects from "./screens/projects.mjs";
import search from "./screens/search.mjs";
import settings from "./screens/settings.mjs";
import shell from "./screens/shell.mjs";
import skills from "./screens/skills.mjs";
import sources from "./screens/sources.mjs";
import welcome from "./screens/welcome.mjs";
import workspaces from "./screens/workspaces.mjs";

/**
 * What the sample workspace puts in front of the app on every page load, in the order it comes.
 * A person deals with each once and then uses the app, so the tools do the same before they walk
 * the screens: until the first is answered, a dialog covers every screen and nothing behind it
 * can be checked or seen. Each is a state of its own too, checked and pictured before its answer.
 *
 * `ready` is true once it's on show (waited for up to `within` ms), `open` brings its full view
 * up, and `answer` is the steps that put it away with the answer that changes least: this app's
 * own preferences kept, and the agent's call denied (what no answer does after two minutes).
 */
/**
 * Script: the "Answer" button of the needs-you block, of the Overview's own list (named
 * "Answer: …" there), or of the phone's strip. Where the strip is
 * in its compact form (a short screen) the button shows a glyph and "Answer" is its name.
 */
const ANSWER = `[...document.querySelectorAll("button")].find((b) => (b.getAttribute("aria-label") ?? b.textContent.trim()).split(":")[0] === "Answer")`;

export const INTERRUPTIONS = [
  {
    // src/mock/settings.ts (D149): the workspace's backup differs from this app's preferences.
    // Every setting's switch starts off, so the answer that changes nothing is the button as it
    // first reads, "Keep my settings" (Sean, 2026-11-21). The check confirms no switch is on.
    name: "The workspace's preferences question",
    within: 3000,
    ready: has("[role=dialog] button", "Keep my settings"),
    answer: [
      `![...document.querySelectorAll("[role=dialog] [role=switch]")].some((s) => s.getAttribute("aria-checked") === "true" || s.getAttribute("data-state") === "checked")`,
      press("[role=dialog] button", "Keep my settings"),
    ],
    sean: { area: "prefs", screen: "question" },
  },
  {
    // src/mock/approvals.ts (D199; the briefs' Y-26): four seconds in, an agent asks first. It
    // arrives as the needs-you block (the strip on a phone), and no toast. It is ready when that
    // block's "Answer" shows, and that press opens the layer: a review dialog, a sheet on a
    // phone, with focus on "Deny", the safe answer. It is answered with Deny (what no answer
    // does after two minutes); the layer then closes by itself, since nothing is left, and a
    // toast says "Denied: …".
    name: "Ask first: an agent's call waiting",
    within: 8000,
    ready: `!!(${ANSWER})`,
    // Once the toast of the answer before it has left, so the layer is pictured by itself.
    open: `(async () => { for (let i = 0; i < 80 && document.querySelector("[data-sonner-toast]"); i++) await new Promise((r) => setTimeout(r, 100)); const b = ${ANSWER}; if (!b) return false; b.click(); return true; })()`,
    answer: [
      press("[role=dialog] button[data-safe]"),
      // The layer closes by itself once the one call is answered, and a toast says what was answered.
      `(async () => { for (let i = 0; i < 60; i++) { if (![...document.querySelectorAll("[role=dialog] h2")].some((h) => h.textContent.trim() === "Waiting for your answer")) return true; await new Promise((r) => setTimeout(r, 50)); } return false; })()`,
      `(async () => { for (let i = 0; i < 60; i++) { if ([...document.querySelectorAll("[data-sonner-toast]")].some((t) => t.textContent.trim().startsWith("Denied: "))) return true; await new Promise((r) => setTimeout(r, 50)); } return false; })()`,
    ],
    sean: { area: "ask-first", screen: "dialog" },
  },
  {
    // src/mock/guard.ts (L1.6, SY-05): ten seconds in, an agent asks to archive three items. The
    // confirm dialog opens by itself, with focus on Cancel, the safe answer. It is answered with
    // Cancel (what no answer does after two minutes), and a toast says nothing was proposed.
    name: "Confirm a destructive action: an agent's retire waiting",
    within: 14000,
    // Once the toast of the answer before it has left too: one still fading reads as faint text over the dialog.
    ready: `${has("[role=dialog] h2", "Archive these 3 items?")} && !document.querySelector("[data-sonner-toast]")`,
    answer: [
      press("[role=dialog] button", "Cancel"),
      `(async () => { for (let i = 0; i < 60; i++) { if ([...document.querySelectorAll("[data-sonner-toast]")].some((t) => t.textContent.trim().startsWith("Cancelled: "))) return true; await new Promise((r) => setTimeout(r, 50)); } return false; })()`,
    ],
    sean: { area: "guard", screen: "confirm" },
  },
];

/**
 * Every screen, and the states that open over one: the 14 places and the shell, always in this
 * order. The shell is last, since what it opens covers the app.
 */
export const SCREENS = [
  ...overview, ...checks, ...harnesses, ...history, ...knowledge, ...graph, ...projects, ...skills,
  ...agents, ...settings, ...search, ...workspaces, ...welcome, ...shell,
  ...devices,
  ...sources,
  ...coordination,
];

/** The app follows the system's light or dark setting until someone picks one, so the browser's is set. */
export const THEMES = ["light", "dark"];
