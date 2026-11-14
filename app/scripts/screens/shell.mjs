// The shell: what opens over any place (the command palette). Last in the walk: an entry that
// opens something is followed by a fresh window.
// One entry per screen or state; screens.mjs says what an entry holds and joins the places' lists.

export default [
  {
    name: "Command palette",
    route: "/",
    open: `document.dispatchEvent(new KeyboardEvent("keydown", { key: "k", metaKey: true, ctrlKey: true, bubbles: true }))`,
  },
];
