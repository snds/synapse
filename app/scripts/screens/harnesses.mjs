// Harnesses: its views, and what opens over each.
// One entry per screen or state; screens.mjs says what an entry holds and joins the places' lists.

export default [
  { name: "Harnesses", route: "/harnesses" },
  { name: "Harnesses: a harness's sheet", route: "/harnesses?harness=visual-qa.literal" },
  // The sample's run that waits for a person's call (src/mock/harnesses.ts). Until 2026-11-13 this
  // named a run the sample no longer has, so the screen was Harnesses with nothing open.
  { name: "Harnesses: a run waiting for a person", route: "/harnesses?run=run-c517c0ba11a5a24b" },
  { name: "Harnesses: recent runs", route: "/harnesses?tab=runs" },
  { name: "Harnesses: checks", route: "/harnesses?tab=checks" },
  { name: "Harnesses: gates", route: "/harnesses?tab=gates" },
];
