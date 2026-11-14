// Checks (Health today): its views, and what opens over each.
// One entry per screen or state; screens.mjs says what an entry holds and joins the places' lists.

export default [
  { name: "Health: issues", route: "/health" },
  { name: "Health: an issue's sheet", route: "/health?issue=frontmatter.portable%3A07-projects%2F18-bootstrap-generator%2FSPEC.md" },
  { name: "Health: a waiting fix's sheet", route: "/health?tab=fixes&fix=001-fix-1-issue-in-1-file" },
  { name: "Health: tools", route: "/health?tab=tools" },
  { name: "Health: a tool run's sheet", route: "/health?tab=tools&run=run-2" },
  { name: "Health: create and import", route: "/health?tab=scores" },
  { name: "Health: waiting fixes", route: "/health?tab=fixes" },
];
