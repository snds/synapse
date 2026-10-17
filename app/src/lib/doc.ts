import { EditorState, type Extension } from "@codemirror/state";
import type { Chunk } from "../generated/Chunk";
import type { Entry } from "../generated/Entry";

// The Library editor's document rules (Stage 2 item 9), apart from any view so `npm test` can
// check them in Node. They are the editor spike's five rules (spikes/editor-roundtrip/RESULT.md):
// the file's own line ending, read back with sliceDoc(), strict decoding, no silent normalizing,
// and no save when nothing changed.

/** A document whose line breaks are the file's own: a lone "\n" in a CRLF file stays a character. */
export function docState(text: string, ending: string, extensions: Extension[] = []): EditorState {
  return EditorState.create({ doc: text, extensions: [EditorState.lineSeparator.of(ending), ...extensions] });
}

/** The document's exact text. Never `doc.toString()`, which joins every line with "\n". */
export function readBack(state: EditorState): string {
  return state.sliceDoc();
}

/** True when a text uses more than one kind of line ending. */
export function mixedEndings(text: string): boolean {
  const crlf = /\r\n/.test(text);
  const lf = /(?<!\r)\n/.test(text);
  const cr = /\r(?!\n)/.test(text);
  return Number(crlf) + Number(lf) + Number(cr) > 1;
}

/** The frontmatter block's text, or "" when there's none. Used to refresh the form only when it changes. */
export function frontmatterBlock(text: string): string {
  const m = /^---\r?\n[\s\S]*?\r?\n---(?:\r?\n|$)/.exec(text);
  return m ? m[0] : "";
}

export type Heading = { level: number; text: string; from: number };

/**
 * The headings, for the outline: ATX headings outside the frontmatter and fenced code. `from` is
 * the heading's offset in the text.
 */
export function outline(text: string): Heading[] {
  const out: Heading[] = [];
  let at = frontmatterBlock(text).length;
  let fence: string | null = null;
  for (const line of text.slice(at).split(/(?<=\r\n|\n|\r(?!\n))/)) {
    const bare = line.replace(/\r?\n$|\r$/, "");
    const f = /^\s{0,3}(`{3,}|~{3,})/.exec(bare);
    if (f) fence = fence === null ? f[1][0] : bare.trimStart().startsWith(fence) ? null : fence;
    else if (fence === null) {
      const h = /^ {0,3}(#{1,6})[ \t]+(.*?)[ \t#]*$/.exec(bare);
      if (h) out.push({ level: h[1].length, text: h[2], from: at });
    }
    at += line.length;
  }
  return out;
}

export type Folder = { name: string; path: string; folders: Folder[]; files: Entry[] };

/** The file list as folders, each sorted: folders first, then files, by name. */
export function buildTree(entries: Entry[]): Folder {
  const root: Folder = { name: "", path: "", folders: [], files: [] };
  for (const e of entries) {
    const parts = e.path.split("/");
    let at = root;
    for (const name of parts.slice(0, -1)) {
      const path = at.path ? `${at.path}/${name}` : name;
      let next = at.folders.find((f) => f.name === name);
      if (!next) {
        next = { name, path, folders: [], files: [] };
        at.folders.push(next);
      }
      at = next;
    }
    at.files.push(e);
  }
  const sort = (f: Folder) => {
    f.folders.sort((a, b) => a.name.localeCompare(b.name));
    f.files.sort((a, b) => a.path.localeCompare(b.path));
    f.folders.forEach(sort);
  };
  sort(root);
  return root;
}

/** The names a wikilink can use for a file: its base name without `.md`, or its skill's folder. */
export function linkName(path: string): string {
  const parts = path.split("/");
  const file = parts[parts.length - 1];
  if (file === "SKILL.md" && parts.length > 1) return parts[parts.length - 2];
  return file.replace(/\.md$/, "");
}

/** The file a wikilink target names, if any. */
export function resolveLink(target: string, entries: Entry[]): string | undefined {
  const t = target.split(/[#|]/)[0].trim();
  return (
    entries.find((e) => e.path === t || e.path === `${t}.md`)?.path ??
    entries.find((e) => e.path.endsWith(".md") && linkName(e.path) === t)?.path
  );
}

export type Choice = "mine" | "theirs" | "both";

/** A merge's text with a choice made for each conflict, in order. */
export function resolveMerge(chunks: Chunk[], choices: Choice[]): string {
  let n = 0;
  return chunks
    .map((c) => {
      if (c.kind === "same") return c.text;
      const choice = choices[n++] ?? "mine";
      return choice === "mine" ? c.mine : choice === "theirs" ? c.theirs : c.mine + c.theirs;
    })
    .join("");
}

/**
 * The smallest single change from one text to another, in document positions: what's between their
 * common start and end. Replacing the whole document would lose the cursor and make undo jump.
 *
 * A document counts each line break as one position, whatever its bytes, so with CRLF the string
 * offsets are converted, and the change never splits a CRLF in two.
 */
export function minimalChange(before: string, after: string, ending: string): { from: number; to: number; insert: string } {
  let start = 0;
  const max = Math.min(before.length, after.length);
  while (start < max && before[start] === after[start]) start++;
  let end = 0;
  while (end < max - start && before[before.length - 1 - end] === after[after.length - 1 - end]) end++;
  if (ending === "\r\n") {
    if (start > 0 && before[start - 1] === "\r" && before[start] === "\n") start--;
    const to = before.length - end;
    if (end > 0 && before[to - 1] === "\r" && before[to] === "\n") end--;
  }
  const position = (offset: number) => toPosition(before, offset, ending);
  return {
    from: position(start),
    to: position(before.length - end),
    insert: after.slice(start, after.length - end),
  };
}

/** A string offset in the exact text, as a document position: each line break counts as one. */
export function toPosition(text: string, offset: number, ending: string): number {
  return ending.length === 1 ? offset : offset - text.slice(0, offset).split(ending).length + 1;
}

export type FactSlot = { fact: string; value: string; from: number };

/** The fact slots in a text (`<!-- sy:fact <node>.<field> -->value<!-- /sy:fact -->`), in order. */
export function factSlots(text: string): FactSlot[] {
  const out: FactSlot[] = [];
  for (const m of text.matchAll(/<!-- sy:fact (\S+?)(?: [^>]*)? -->([\s\S]*?)<!-- \/sy:fact -->/g)) {
    out.push({ fact: m[1], value: m[2], from: m.index ?? 0 });
  }
  return out;
}
