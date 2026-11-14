// The graph, a view of Knowledge.
// One entry per screen or state; screens.mjs says what an entry holds and joins the places' lists.

export default [
  { name: "Graph", route: "/graph" },
  { name: "Graph: a node's sheet", route: "/graph?node=03-skills%2Flead-ui-designer%2FSKILL.md" },
  { name: "Graph: the list", route: "/graph?view=list" },
];
