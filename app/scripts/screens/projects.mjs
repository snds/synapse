// Projects.
// One entry per screen or state; screens.mjs says what an entry holds and joins the places' lists.

/** Opens New project from the page's own button, and waits for its form. */
const OPEN_NEW_PROJECT = `(async () => { const b = [...document.querySelectorAll("button")].find((x) => x.offsetParent !== null && x.textContent.trim() === "New project"); if (!b) throw new Error("no New project button"); b.click(); for (let i = 0; i < 60; i++) { if (document.querySelector("[role=dialog] input")) { await new Promise((r) => setTimeout(r, 400)); document.activeElement?.blur(); return true; } await new Promise((r) => setTimeout(r, 50)); } throw new Error("the form didn't open"); })()`;

export default [
  { name: "Projects", route: "/projects" },
  { name: "Projects: New project", route: "/projects", open: OPEN_NEW_PROJECT },
  { name: "Projects: a link to a status-page item", route: "/projects?item=test-c8" },
];
