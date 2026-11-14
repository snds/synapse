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
//   viewport  { width, height }: the screen only exists at another size than the run's (the
//           medium width's drawer). The window takes that size for this entry and goes back after.
//   sample  a sample case (src/mock/cases.ts) set while the screen is on show and cleared after:
//           "loading", "failed", or one of a lane's own.
//   sean    { area, screen, drawn, only }: the screen is one Sean is sent pictures of
//           (`shots --sean`), saved as <area>--<screen>__<phone|desktop>__<graphite|stone>.png.
//           `drawn` lists the sizes Figma draws it at (those go to drawn/, the rest to undrawn/).
//           `only` narrows the sizes pictured: ["phone"] or ["desktop"].

import { has, press, pressInSheet } from "./headless.mjs";
import agents from "./screens/agents.mjs";
import checks from "./screens/checks.mjs";
import graph from "./screens/graph.mjs";
import harnesses from "./screens/harnesses.mjs";
import history from "./screens/history.mjs";
import knowledge from "./screens/knowledge.mjs";
import overview from "./screens/overview.mjs";
import personas from "./screens/personas.mjs";
import projects from "./screens/projects.mjs";
import search from "./screens/search.mjs";
import settings from "./screens/settings.mjs";
import shell from "./screens/shell.mjs";
import skills from "./screens/skills.mjs";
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
export const INTERRUPTIONS = [
  {
    // src/mock/settings.ts (D149): the workspace's backup differs from this app's preferences.
    // A dialog (a sheet on a phone) that only an answer closes: the choice that changes nothing,
    // "Keep this app's", is the one already chosen, so the answer keeps it and presses "Use these".
    name: "The workspace's preferences question",
    within: 3000,
    ready: has("[role=dialog] button", "Use these"),
    answer: [
      `[...document.querySelectorAll("[role=dialog] [role=radio]")].some((r) => r.getAttribute("aria-checked") === "true" && (r.getAttribute("aria-label") ?? document.getElementById(r.getAttribute("aria-labelledby") ?? "")?.textContent ?? r.textContent).trim() === "Keep this app's")`,
      press("[role=dialog] button", "Use these"),
    ],
    sean: { area: "prefs", screen: "question" },
  },
  {
    // src/mock/approvals.ts (D199): four seconds in, an agent asks first. Denied, then closed.
    name: "Ask first: an agent's call waiting",
    within: 8000,
    ready: has("[data-sonner-toast] button", "Review"),
    open: press("[data-sonner-toast] button", "Review"),
    answer: [press("[role=dialog] button", "Deny"), pressInSheet("Waiting for your answer", "[data-slot=sheet-close]")],
  },
];

/**
 * Every screen, and the states that open over one: the 14 places and the shell, always in this
 * order. The shell is last, since what it opens covers the app.
 */
export const SCREENS = [
  ...overview, ...checks, ...harnesses, ...history, ...knowledge, ...graph, ...projects, ...skills,
  ...personas, ...agents, ...settings, ...search, ...workspaces, ...welcome, ...shell,
];

/** The app follows the system's light or dark setting until someone picks one, so the browser's is set. */
export const THEMES = ["light", "dark"];
