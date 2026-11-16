// Personas: the list beside the persona chosen (Y-27), pushed on a phone.
// One entry per screen or state; screens.mjs says what an entry holds and joins the places' lists.

import { press } from "../headless.mjs";

/** Script that waits until `test` (script text) is true, at most two seconds, and says whether it was. */
const until = (test) => `(async () => { for (let i = 0; i < 40; i++) { if (${test}) return true; await new Promise((r) => setTimeout(r, 50)); } return false; })()`;

export default [
  { name: "Personas", route: "/personas", sean: { area: "personas", screen: "list", drawn: ["phone", "desktop"] } },
  { name: "Personas: a persona open", route: "/personas?persona=acme", sean: { area: "personas", screen: "detail", drawn: ["desktop"] } },
  // The persona dialog's colour menu (Synapse 11): five swatches, each named by its swatch ("Plum").
  {
    name: "Personas: new persona",
    route: "/personas",
    open: `(async () => { if (!(await ${press("button", "New persona")})) return false; return await ${until(`!!document.querySelector("[role=dialog] [role=radiogroup][aria-label=Colour]")`)}; })()`,
    sean: { area: "personas", screen: "new-persona" },
  },
];
