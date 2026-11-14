// Workspaces: Import, Import into this workspace, and Create.
// One entry per screen or state; screens.mjs says what an entry holds and joins the places' lists.

export default [
  { name: "Import: ready to scan", route: "/import?id=imp-sample-2" },
  { name: "Import: the review", route: "/import?id=imp-sample-1" },
  { name: "Import: a finding's sheet", route: "/import?id=imp-sample-1&finding=f-imp-sample-1-0003" },
  { name: "Import into this workspace", route: "/merge" },
  { name: "Create: the first step", route: "/create" },
];
