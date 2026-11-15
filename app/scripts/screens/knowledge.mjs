// Knowledge: the views (List: Needs a fix, then Recent; Folders) beside the note, pushed on a phone.
// One entry per screen or state; screens.mjs says what an entry holds and joins the places' lists.

export default [
  // The drawn List view (Mobile / 08, Desktop / 06 list): Needs a fix, then Recent. The note beside
  // it is still the editor, not the drawn read view, so only the list is one Sean is sent.
  { name: "Library", route: "/library", sean: { area: "knowledge", screen: "list", drawn: ["phone"], only: ["phone"] } },
  { name: "Knowledge: folders", route: "/library?view=folders" },
  { name: "Library: a file open", route: "/library?file=03-skills%2Fuid-color-for-ui%2FSKILL.md" },
  { name: "Library: a link to a heading", route: "/library?file=03-skills%2Fuid-color-for-ui%2FSKILL.md&item=contrast" },
];
