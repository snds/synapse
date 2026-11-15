// Agents: the agent apps and hosted surfaces beside the one chosen (Y-28), pushed on a phone.
// One entry per screen or state; screens.mjs says what an entry holds and joins the places' lists.

export default [
  { name: "Agents", route: "/agents", sean: { area: "agents", screen: "list", drawn: ["phone", "desktop"] } },
  { name: "Agents: an app open", route: "/agents?app=claude-code", sean: { area: "agents", screen: "detail", drawn: ["desktop"] } },
  { name: "Agents: a hosted surface open", route: "/agents?app=connector%3Achatgpt%3Alinear", sean: { area: "agents", screen: "hosted" } },
];
