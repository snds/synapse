/**
 * Baton text as the Markdown it is (Sean's UI review round 2, F17). Baton fields are inline
 * Markdown: bold, emphasis, code, links. Shown raw, `**Sean:**` and backticks read as noise; 101 of
 * the real workspace's 179 fields carry some. This parses the inline subset into spans the
 * renderer turns into elements; nothing here is ever HTML, so nothing in a file can inject any.
 */

export type Span =
  | { kind: "text"; text: string }
  | { kind: "strong"; text: string }
  | { kind: "em"; text: string }
  | { kind: "code"; text: string }
  | { kind: "link"; text: string; href: string };

const INLINE = /(`[^`\n]+`)|\*\*([^*\n]+?)\*\*|\[([^\]\n]+)\]\(([^)\s]+)\)|(?<![\w*])\*([^*\n]+?)\*(?![\w*])|(?<![\w_])_([^_\n]+?)_(?![\w_])/g;

/** The inline Markdown of one piece of text, as spans. */
export function spans(text: string): Span[] {
  const out: Span[] = [];
  let at = 0;
  for (const m of text.matchAll(INLINE)) {
    const i = m.index ?? 0;
    if (i > at) out.push({ kind: "text", text: text.slice(at, i) });
    if (m[1]) out.push({ kind: "code", text: m[1].slice(1, -1) });
    else if (m[2]) out.push({ kind: "strong", text: m[2] });
    else if (m[3]) out.push({ kind: "link", text: m[3], href: m[4] });
    else out.push({ kind: "em", text: m[5] ?? m[6] });
    at = i + m[0].length;
  }
  if (at < text.length) out.push({ kind: "text", text: text.slice(at) });
  return out;
}

/** The text without its Markdown: for a title attribute, a search, a one-line summary. */
export function plain(text: string): string {
  return spans(text).map((s) => s.text).join("");
}

/**
 * The first sentence, and the rest. A sentence ends at ". ", "! " or "? " outside code and links,
 * so a lead never stops inside `a.b` or a URL. A first sentence longer than `max` characters is
 * cut at the last word that fits.
 */
export function lead(text: string, max = 220): { lead: string; rest: string } {
  const t = text.trim();
  let depth = 0;
  for (let i = 0; i < t.length - 1; i++) {
    const c = t[i];
    if (c === "`") depth = depth ? 0 : 1;
    else if (c === "[" || c === "(") depth++;
    else if ((c === "]" || c === ")") && depth > 0) depth--;
    else if (!depth && ".!?".includes(c) && t[i + 1] === " " && i > 0) {
      return clip(t.slice(0, i + 1), t.slice(i + 2), max);
    }
  }
  return clip(t, "", max);
}

function clip(first: string, rest: string, max: number) {
  if (first.length <= max) return { lead: first, rest };
  const cut = first.lastIndexOf(" ", max);
  const at = cut > max / 2 ? cut : max;
  return { lead: `${first.slice(0, at)}…`, rest: `${first.slice(at).trimStart()}${rest ? ` ${rest}` : ""}` };
}

/** One step of a next action: who it's for (from a bold lead like `**Sean:**`) and what it says. */
export type Step = { owner?: string; text: string };

/**
 * A baton's next action split into steps by owner. A bold lead ending in a colon (`**Sean:**`,
 * `**Claude, once the certificate exists:**`) starts a step for that owner; text before the first
 * lead is a step with no owner. Without any lead, the whole field is one step.
 */
export function steps(text: string): Step[] {
  const LEAD = /\*\*([^*\n]{1,80}?):\*\*\s*/g;
  const marks = [...text.matchAll(LEAD)];
  if (!marks.length) return text.trim() ? [{ text: text.trim() }] : [];
  const out: Step[] = [];
  const head = text.slice(0, marks[0].index).trim();
  if (head) out.push({ text: head });
  marks.forEach((m, n) => {
    const from = (m.index ?? 0) + m[0].length;
    const to = n + 1 < marks.length ? marks[n + 1].index : text.length;
    const body = text.slice(from, to).trim();
    if (body) out.push({ owner: m[1].trim(), text: body });
  });
  return out;
}

/** Who a step's owner is, as the app groups them: the person, an agent, or someone else. */
export function ownerKind(owner: string | undefined, person: string): "you" | "agent" | "other" {
  if (!owner) return "other";
  const o = owner.toLowerCase();
  if (o.startsWith(person.toLowerCase()) || o.startsWith("you")) return "you";
  if (/^(claude|agent|codex|cursor|gpt|gemini|the agent)/.test(o)) return "agent";
  return "other";
}
