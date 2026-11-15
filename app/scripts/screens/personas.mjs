// Personas: the list beside the persona chosen (Y-27), pushed on a phone.
// One entry per screen or state; screens.mjs says what an entry holds and joins the places' lists.

export default [
  { name: "Personas", route: "/personas", sean: { area: "personas", screen: "list", drawn: ["phone", "desktop"] } },
  { name: "Personas: a persona open", route: "/personas?persona=acme", sean: { area: "personas", screen: "detail", drawn: ["desktop"] } },
];
