// History (Y-22): one list of overrides, runs and check runs, merged by time, with chips by kind.
// One entry per screen or state; screens.mjs says what an entry holds and joins the places' lists.

export default [
  { name: "History", route: "/history", sean: { area: "history", screen: "list" } },
  { name: "History: an override's sheet", route: "/history?override=ovr-20261029-1a2b3c", sean: { area: "history", screen: "override" } },
  // Third pass: runs and check runs join the list, each with its own detail.
  { name: "History: runs", route: "/history?kind=runs", sean: { area: "history", screen: "runs" } },
  { name: "History: a tool run", route: "/history?run=tool%3Arun-2", sean: { area: "history", screen: "tool-run" } },
  { name: "History: a check run", route: "/history?kind=checks&run=check%3A2026-10-17T01%3A00%3A00.000Z", sean: { area: "history", screen: "check-run" } },
];
