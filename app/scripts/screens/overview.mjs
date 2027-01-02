// Overview (drawn Mobile / 01 and Desktop / 01; the parts not drawn are brief Y-06).
// One entry per screen or state; screens.mjs says what an entry holds and joins the places' lists.

export default [
  { name: "Home", route: "/", sean: { area: "overview", screen: "health", drawn: ["phone", "desktop"] } },
  { name: "Overview: nothing waits", route: "/", sample: "waits:none", sean: { area: "overview", screen: "clear" } },
  { name: "Agents ask", route: "/asks", sean: { area: "overview", screen: "asks" } },
  { name: "Agents ask: a change", route: "/asks?ask=change:002-harness-research-finding-v2", sean: { area: "overview", screen: "ask-change" } },
  { name: "Agents ask: a setup change", route: "/asks?ask=setup:req-2", sean: { area: "overview", screen: "ask-setup" } },
];
