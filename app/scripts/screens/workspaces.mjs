// Workspaces: Imports, Import into this workspace, and New workspace.
// One entry per screen or state; screens.mjs says what an entry holds and joins the places' lists.

export default [
  // Third pass (Y-23): the imports beside the one open, its steps as a step list and folding sections.
  { name: "Imports", route: "/import", sean: { area: "imports", screen: "list" } },
  { name: "Import: ready to scan", route: "/import?id=imp-sample-2", sean: { area: "imports", screen: "ready-to-scan" } },
  { name: "Import: the review", route: "/import?id=imp-sample-1", sean: { area: "imports", screen: "review" } },
  { name: "Import: a finding's sheet", route: "/import?id=imp-sample-1&finding=f-imp-sample-1-0003" },
  // Y-24 and Y-25: one column with its own head; the steps as a list beside the step.
  { name: "Import into this workspace", route: "/merge", sean: { area: "imports", screen: "into-this-workspace" } },
  // Import through the holding area (L6.9): SY-100 to SY-104.
  { name: "Import: pick a folder", route: "/import/holding", sean: { area: "imports", screen: "holding-pick", drawn: ["desktop"] } },
  { name: "Import: the quick scan", route: "/import/holding?id=workspace&step=scan", sean: { area: "imports", screen: "holding-scan", drawn: ["desktop"] } },
  { name: "Import: the holding area", route: "/import/holding?id=workspace&step=sort&item=03-skills%2Flegion-project", sean: { area: "imports", screen: "holding-area", drawn: ["desktop"] } },
  { name: "Import: promote in batches", route: "/import/holding?id=workspace&step=promote&batch=2", sean: { area: "imports", screen: "holding-promote", drawn: ["desktop"] } },
  { name: "Import: map the layout", route: "/import/holding?id=workspace&step=map", sean: { area: "imports", screen: "holding-map", drawn: ["desktop"] } },
  // Step 0 (Y-23): which folder, and where it goes; the address opens it. Then the plan for a folder named in the address.
  { name: "Imports: import a folder", route: "/import?new=1", open: `(async () => { for (let i = 0; i < 60; i++) { if ([...document.querySelectorAll("[role=dialog]")].some((d) => d.textContent.includes("Where it goes"))) return true; await new Promise((r) => setTimeout(r, 50)); } return false; })()`, sean: { area: "imports", screen: "import-a-folder" } },
  { name: "Import into this workspace: the plan", route: "/merge?path=%2FUsers%2Fyou%2FDocuments%2Fvault", sean: { area: "imports", screen: "into-this-workspace-plan" } },
  { name: "Create: the first step", route: "/create", sean: { area: "new-workspace", screen: "first-step" } },
];
