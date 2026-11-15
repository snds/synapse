// History.
// One entry per screen or state; screens.mjs says what an entry holds and joins the places' lists.

export default [
  { name: "History", route: "/history", sean: { area: "history", screen: "list" } },
  { name: "History: an override's sheet", route: "/history?override=ovr-20261029-1a2b3c", sean: { area: "history", screen: "override" } },
];
