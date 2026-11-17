// The printable recovery kit (L5.15, D259): one self-contained page, made here from the words and
// the QR, never uploaded. The service opens it in the system browser to print (or save as PDF), or
// saves it as a file. No React and no engine call, so `npm test` runs it directly.
//
// The page holds the QR code, the 24 words, and where the workspace lives. The kit's link sits in
// a `<meta>` too, so the phone's restore page can read the saved file (SY-P8, "Use the kit file").

export type KitPageInput = {
  /** The app's name, from the brand file. */
  app: string;
  /** The workspace's name, as people know it ("snds/workspace"). */
  workspace: string;
  /** The 24 words, in order. */
  words: string[];
  /** What the QR holds: the phone's restore link. */
  link: string;
  /** The QR code as SVG markup, made by Unicron's encoder. */
  qrSvg: string;
  /** The relay's address and its workspace id, when there is one. */
  relay: string | null;
  relayWorkspace: string | null;
  /** When the kit was made, `YYYY-MM-DD`. */
  made: string;
};

const esc = (s: string) =>
  s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");

/** The whole page. Plain black on white, so it prints the same from any browser. */
export function kitPage(k: KitPageInput): string {
  if (k.words.length !== 24) throw new Error("a recovery kit has 24 words");
  const words = k.words
    .map((w, i) => `<li><span class="n">${String(i + 1).padStart(2, "0")}</span> ${esc(w)}</li>`)
    .join("");
  const where = [
    `<dt>Workspace</dt><dd>${esc(k.workspace)}</dd>`,
    k.relay ? `<dt>Relay</dt><dd>${esc(k.relay)}</dd>` : "",
    k.relayWorkspace ? `<dt>Relay workspace</dt><dd>${esc(k.relayWorkspace)}</dd>` : "",
    `<dt>Made</dt><dd>${esc(k.made)}</dd>`,
  ].join("");
  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="sy-recovery-kit" content="${esc(k.link)}">
<title>${esc(k.app)} recovery kit · ${esc(k.workspace)}</title>
<style>
  :root { color-scheme: light; }
  body { margin: 0; background: #fff; color: #000; font: 14px/1.45 -apple-system, "Segoe UI", Helvetica, Arial, sans-serif; }
  main { max-width: 720px; margin: 0 auto; padding: 40px 32px; }
  h1 { font-size: 26px; margin: 0 0 4px; }
  .lead { margin: 0 0 24px; }
  .top { display: flex; gap: 32px; align-items: flex-start; }
  .qr svg { width: 220px; height: 220px; display: block; }
  dl { display: grid; grid-template-columns: max-content 1fr; gap: 4px 16px; margin: 0; }
  dt { font-weight: 600; }
  dd { margin: 0; overflow-wrap: anywhere; }
  h2 { font-size: 15px; margin: 28px 0 8px; text-transform: uppercase; letter-spacing: .04em; }
  ol { list-style: none; padding: 0; margin: 0; display: grid; grid-template-columns: repeat(4, 1fr); gap: 10px 16px; }
  li { font: 16px/1.4 ui-monospace, Menlo, Consolas, monospace; border-bottom: 1px solid #999; padding: 4px 0; }
  .n { color: #555; font-size: 12px; }
  .keep { margin-top: 28px; border: 2px solid #000; padding: 12px 16px; }
  @media print { main { padding: 0; } }
</style>
</head>
<body>
<main>
<h1>${esc(k.app)} recovery kit</h1>
<p class="lead">Anyone who has it can get into your workspace.</p>
<div class="top">
<div class="qr" role="img" aria-label="QR code to restore ${esc(k.app)} on a phone">${k.qrSvg}</div>
<dl>${where}</dl>
</div>
<h2>The 24 words</h2>
<ol>${words}</ol>
<p class="keep">Keep it like a passport. A new kit stops this one working.</p>
</main>
</body>
</html>
`;
}

/** The date a kit was made, `YYYY-MM-DD`, from seconds since 1970, in local time. */
export function madeDay(at: number | null): string {
  if (at == null) return "";
  const d = new Date(at * 1000);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}
