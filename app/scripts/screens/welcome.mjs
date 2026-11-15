// First run, blocked states, and the address with no place.
// One entry per screen or state; screens.mjs says what an entry holds and joins the places' lists.

const until = (test) => `(async () => { for (let i = 0; i < 60; i++) { if (${test}) return true; await new Promise((r) => setTimeout(r, 50)); } return false; })()`;
const steps = (...all) => `(async () => { let n = 0; for (const step of [${all.map((s) => `async () => (${s})`).join(", ")}]) { n++; if (!(await step())) throw new Error("step " + n + " of this entry's open script found nothing"); } return true; })()`;
const AT_REST = `(async () => { await new Promise((r) => setTimeout(r, 400)); document.activeElement?.blur(); return true; })()`;

export default [
  { name: "An address with no place", route: "/nowhere", sean: { area: "not-found", screen: "page" } },
  // First run (Y-35; third pass): "Connect your agents.", in the focus frame, and its review.
  { name: "First run: connect your agents", route: "/welcome", sean: { area: "first-run", screen: "agents" } },
  {
    name: "First run: what connecting changes",
    route: "/welcome",
    open: steps(
      until(`[...document.querySelectorAll("button")].some((b) => b.textContent.trim().startsWith("Connect "))`),
      `(() => { const b = [...document.querySelectorAll("button")].find((x) => x.textContent.trim().startsWith("Connect ")); b.click(); return true; })()`,
      until(`[...document.querySelectorAll("[role=dialog]")].some((d) => d.textContent.includes("What connecting changes"))`),
      AT_REST,
    ),
    sean: { area: "first-run", screen: "review" },
  },
];
