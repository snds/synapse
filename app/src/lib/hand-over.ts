// A problem handed over as a request (Sean's design decision 2, 2027-01-01). The app starts no agent
// for it: the words open a new Warpcore chat, where they wait to be sent, or go on the clipboard for
// any agent. Plain functions, no React, so `npm test` runs them.
import { LINK_MAX, warpcoreAskUrl } from "./ask.ts";
import { counted } from "./remedy.ts";

/** What is asked for: the problem in plain words, the engine's own note on the fix, and where it is. */
export type HandOver = { title: string; why?: string; fix?: string; files: string[]; more: number };

/** The request, with the first `shown` files listed. */
export function requestText({ title, why, fix, files, more }: HandOver, shown = files.length): string {
  const rest = files.length - Math.min(shown, files.length) + more;
  const list = files.slice(0, shown).map((f) => `- ${f}`);
  if (rest > 0) list.push(list.length ? `- and ${rest.toLocaleString("en-US")} more` : `- ${counted(rest, "file")}`);
  return [
    `Help me fix a problem in my workspace: ${title}.`,
    why,
    "Plan the change first. Show me every file it touches, and change nothing until I approve.",
    fix && `The check's own note: ${fix}`,
    list.length ? `Files:\n${list.join("\n")}` : undefined,
  ].filter(Boolean).join("\n\n");
}

/** The address of a Warpcore chat with the request waiting in it, or null when even its shortest form is too long to open. */
export function requestUrl(base: string, ask: HandOver, from: string): string | null {
  const item = ask.files.length === 1 && !ask.more ? ask.files[0] : null;
  const url = (a: HandOver, shown: number) => warpcoreAskUrl(base, { scope: { title: ask.title, item }, question: requestText(a, shown) } as Parameters<typeof warpcoreAskUrl>[1], from);
  for (let n = ask.files.length; n >= 0; n--) {
    const u = url(ask, n);
    if (u.length <= LINK_MAX) return u;
  }
  const bare = url({ ...ask, fix: undefined }, 0);
  return bare.length <= LINK_MAX ? bare : null;
}
