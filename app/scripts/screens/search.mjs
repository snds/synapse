// Search.
// One entry per screen or state; screens.mjs says what an entry holds and joins the places' lists.

export default [
  { name: "Search: palette", route: "/search?q=palette", sean: { area: "search", screen: "results", drawn: ["desktop"] } },
  { name: "Search: one kind", route: "/search?q=palette&kind=skills", sean: { area: "search", screen: "one-kind" } },
  { name: "Search: nothing matches", route: "/search?q=zzqx", sean: { area: "search", screen: "no-match" } },
];
