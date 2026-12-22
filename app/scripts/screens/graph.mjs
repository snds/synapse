// The graph, a view of Knowledge.
// One entry per screen or state; screens.mjs says what an entry holds and joins the places' lists.

export default [
  // Third pass (Y-15): a view of Knowledge, with the views row, the toolbar on Unicron's parts, the list as a table (rows on a phone).
  { name: "Graph", route: "/graph", sean: { area: "knowledge", screen: "graph" } },
  { name: "Graph: a node's sheet", route: "/graph?node=03-skills%2Flead-ui-designer%2FSKILL.md" },
  { name: "Graph: a file with an issue", route: "/graph?node=03-skills%2Fuid-color-for-ui%2FSKILL.md" },
  { name: "Graph: a file nothing links to", route: "/graph?node=03-skills%2Ffw-dojo%2FSKILL.md" },
  { name: "Graph: the list", route: "/graph?view=list", sean: { area: "knowledge", screen: "graph-list" } },
];
