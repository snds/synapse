// The Sources place's layers (Stage L). The place itself comes with L2.9; the adopt gate (SY-26,
// L2.4) is a layer the shell draws for any way in, so it is reached here through the sample's
// `syDev.adopt`: the item SY-26 is drawn with, and one with hidden text that stops the gate (X7).

const until = (test) => `(async () => { for (let i = 0; i < 40; i++) { if (${test}) return true; await new Promise((r) => setTimeout(r, 50)); } return false; })()`;
const heading = (text) => `[...document.querySelectorAll("[role=dialog] h2")].some((h) => h.textContent.trim() === ${JSON.stringify(text)})`;
const adopt = (item, title) => `(async () => { window.syDev.adopt("obra-superpowers", ${JSON.stringify(item)}); return ${until(`${heading(title)} && !!document.querySelector("[role=dialog] table")`)}; })()`;

export default [
  { name: "Sources: adopt gate", route: "/", open: adopt("skills/test-driven-development", "Adopt test-driven-development"), sean: { area: "sources", screen: "adopt-gate", drawn: ["desktop"], only: ["desktop"] } },
  { name: "Sources: adopt gate, hidden text", route: "/", open: adopt("skills/hidden-helper", "Adopt hidden-helper") },
];
