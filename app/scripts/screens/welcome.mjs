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
  // The app isn't signed in: its sign-in follows Connect by itself (design decision 4).
  {
    name: "First run: sign in next",
    route: "/welcome",
    sample: "signin:out",
    open: steps(
      until(`[...document.querySelectorAll("button")].some((b) => b.textContent.trim().startsWith("Connect "))`),
      `(() => { const b = [...document.querySelectorAll("button")].find((x) => x.textContent.trim().startsWith("Connect ")); b.click(); return true; })()`,
      until(`[...document.querySelectorAll("[role=dialog] button")].some((b) => b.textContent.trim() === "Connect" && !b.disabled && b.getAttribute("aria-disabled") !== "true")`),
      `(() => { const b = [...document.querySelectorAll("[role=dialog] button")].find((x) => x.textContent.trim() === "Connect"); b.click(); return true; })()`,
      until(`[...document.querySelectorAll("[role=dialog]")].some((d) => d.textContent.includes("Sign in to Claude Code"))`),
      AT_REST,
    ),
    sean: { area: "first-run", screen: "sign-in" },
  },
  // Starting a workspace (Stage L item L6.6): the welcome (SY-80), the nine starter kits (SY-85),
  // the blank skeleton (SY-86), and the step after a pick. A full window, with no sidebar.
  { name: "Start: welcome", route: "/start", sean: { area: "start", screen: "welcome", drawn: ["desktop"] } },
  { name: "Start: starter kits", route: "/start?view=kits", sean: { area: "start", screen: "personas", drawn: ["desktop"] } },
  { name: "Start: blank workspace", route: "/start?view=blank", sean: { area: "start", screen: "blank", drawn: ["desktop"] } },
  { name: "Start: after a pick", route: "/start?view=preview&pick=designer", sean: { area: "start", screen: "picked" } },
  // Preview and write (Stage L item L6.7): the preview (SY-87), once a name is given and the catalog
  // items are read (one fails in the sample, so it shows linked instead), and done (SY-88).
  {
    name: "Start: preview",
    route: "/start?view=preview&pick=designer",
    open: steps(
      until(`!!document.querySelector("form input")`),
      `(() => { const i = document.querySelector("form input"); Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(i, "Ada Lovelace"); i.dispatchEvent(new Event("input", { bubbles: true })); return true; })()`,
      `(async () => { await new Promise((r) => setTimeout(r, 50)); document.querySelector("form button[type=submit]").click(); return true; })()`,
      until(`[...document.querySelectorAll("[data-slot=start] h2, [data-slot=start] [role=heading]")].some((h) => h.textContent.includes("Skills"))`),
      AT_REST,
    ),
    sean: { area: "start", screen: "preview", drawn: ["desktop"] },
  },
  { name: "Start: done", route: "/start?view=done&dest=/Users/ada/Projects/workspace&commit=3f9c2e1&files=41", sean: { area: "start", screen: "done", drawn: ["desktop"] } },
  // The interview (Stage L item L6.2): its first question (SY-82). The sample has no agent, so the
  // question shows in the script's own words. SY-84 needs a finished interview, which the app keeps
  // in the window's storage; its picture waits for a sample case that holds one.
  { name: "Start: the interview", route: "/start?view=interview", sean: { area: "start", screen: "interview", drawn: ["desktop"] } },
];
