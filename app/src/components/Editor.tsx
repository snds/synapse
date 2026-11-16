import { useEffect, useImperativeHandle, useRef } from "react";
import { autocompletion, completionKeymap, type CompletionContext, type CompletionResult } from "@codemirror/autocomplete";
import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import { markdown, markdownLanguage } from "@codemirror/lang-markdown";
import { HighlightStyle, syntaxHighlighting, syntaxTree } from "@codemirror/language";
import { highlightSelectionMatches, searchKeymap } from "@codemirror/search";
import { Compartment, EditorState, Prec, type Range } from "@codemirror/state";
import {
  Decoration, type DecorationSet, EditorView, MatchDecorator, ViewPlugin, type ViewUpdate,
  drawSelection, dropCursor, highlightSpecialChars, keymap,
} from "@codemirror/view";
import { tags as t } from "@lezer/highlight";
import { docState, frontmatterBlock, minimalChange, readBack, toPosition } from "@/lib/doc";
import { mod } from "@/lib/keys";

/** What the Library asks of the editor. */
export type EditorHandle = {
  /** The document's exact text (rule 2: sliceDoc, never toString). */
  text(): string;
  /** Changes the document to `after` with the smallest change, so the cursor and undo stay sensible. */
  replace(after: string): void;
  /** Moves the cursor to a string offset in the exact text, and scrolls there. */
  focusAt(offset: number): void;
};

/** Headings by size, emphasis as emphasis, links as links: the look of live preview. */
const look = HighlightStyle.define([
  { tag: t.heading1, fontSize: "1.6em", fontWeight: "700" },
  { tag: t.heading2, fontSize: "1.35em", fontWeight: "700" },
  { tag: t.heading3, fontSize: "1.15em", fontWeight: "600" },
  { tag: [t.heading4, t.heading5, t.heading6], fontWeight: "600" },
  { tag: t.strong, fontWeight: "700" },
  { tag: t.emphasis, fontStyle: "italic" },
  { tag: t.strikethrough, textDecoration: "line-through" },
  { tag: t.link, color: "var(--small-primary)", textDecoration: "underline" },
  { tag: t.url, color: "var(--muted-foreground)" },
  { tag: t.monospace, fontFamily: "var(--font-mono)", fontSize: "0.9em" },
  { tag: [t.processingInstruction, t.meta, t.contentSeparator, t.quote], color: "var(--muted-foreground)" },
]);

/** Marks that live preview hides on lines the cursor isn't on. */
const HIDDEN = new Set(["HeaderMark", "EmphasisMark", "CodeMark", "StrikethroughMark", "LinkMark", "URL"]);

/**
 * Live preview, the way Obsidian does it: markup is hidden except on the lines being edited, so
 * the text reads as a document and every character stays exactly where it is. The frontmatter and
 * fenced code get their own line styles. Nothing here changes the text.
 */
const livePreview = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet;
    constructor(view: EditorView) {
      this.decorations = this.build(view);
    }
    update(u: ViewUpdate) {
      if (u.docChanged || u.selectionSet || u.viewportChanged) this.decorations = this.build(u.view);
    }
    build(view: EditorView): DecorationSet {
      const { state } = view;
      const out: Range<Decoration>[] = [];
      const active = new Set<number>();
      for (const r of state.selection.ranges) {
        for (let l = state.doc.lineAt(r.from).number; l <= state.doc.lineAt(r.to).number; l++) active.add(l);
      }
      // The frontmatter block: its lines styled as data, and nothing in it treated as Markdown.
      const head = state.sliceDoc(0, Math.min(state.doc.length, 20_000));
      const fmEnd = toPosition(head, frontmatterBlock(head).length, state.lineBreak);
      for (let pos = 0; pos < fmEnd; ) {
        const line = state.doc.lineAt(pos);
        out.push(Decoration.line({ class: "cm-frontmatter" }).range(line.from));
        pos = line.to + 1;
      }
      for (const { from, to } of view.visibleRanges) {
        syntaxTree(state).iterate({
          from,
          to,
          enter: (n) => {
            if (n.from < fmEnd) return;
            if (n.name === "FencedCode") {
              for (let pos = n.from; pos <= n.to; ) {
                const line = state.doc.lineAt(pos);
                out.push(Decoration.line({ class: "cm-codeblock" }).range(line.from));
                pos = line.to + 1;
              }
              return;
            }
            if (!HIDDEN.has(n.name) || active.has(state.doc.lineAt(n.from).number)) return;
            const parentNode = n.node.parent;
            const parent = parentNode?.name ?? "";
            if (n.name === "CodeMark" && parent !== "InlineCode") return;
            if ((n.name === "LinkMark" || n.name === "URL") && parent !== "Link") return;
            // `[[name]]` parses as a link inside brackets; wikilinks are handled below.
            if (parent === "Link" && parentNode && state.sliceDoc(parentNode.from - 1, parentNode.from) === "[") return;
            if (n.name === "HeaderMark" && !parent.startsWith("ATXHeading")) return;
            let end = n.to;
            if (n.name === "HeaderMark" && state.sliceDoc(end, end + 1) === " ") end++;
            if (end > n.from) out.push(Decoration.replace({}).range(n.from, end));
          },
        });
      }
      // Wikilinks off the edited lines show their name only: `[[target|alias]]` reads as "alias".
      for (const { from, to } of view.visibleRanges) {
        for (let pos = from; pos <= to; ) {
          const line = state.doc.lineAt(pos);
          if (line.from >= fmEnd && !active.has(line.number)) {
            // Fact slots read as their value, marked as a fact; the markers show when editing the line.
            for (const m of line.text.matchAll(SLOT)) {
              const start = line.from + (m.index ?? 0);
              const open = m[0].indexOf("-->") + 3;
              const close = m[0].lastIndexOf("<!--");
              out.push(Decoration.replace({}).range(start, start + open));
              if (close > open) out.push(Decoration.mark({ class: "cm-fact", attributes: { title: `Fact ${m[1]}` } }).range(start + open, start + close));
              out.push(Decoration.replace({}).range(start + close, start + m[0].length));
            }
            for (const m of line.text.matchAll(WIKILINK)) {
              const start = line.from + (m.index ?? 0);
              const bar = m[1].indexOf("|");
              out.push(Decoration.replace({}).range(start, start + 2 + (bar >= 0 ? bar + 1 : 0)));
              out.push(Decoration.replace({}).range(start + m[0].length - 2, start + m[0].length));
            }
          }
          pos = line.to + 1;
        }
      }
      return Decoration.set(out, true);
    }
  },
  { decorations: (v) => v.decorations },
);

const WIKILINK = /\[\[([^\]\n]+)\]\]/g;
const SLOT = /<!-- sy:fact (\S+?)(?: [^>]*)? -->.*?<!-- \/sy:fact -->/g;

/** `[[wikilinks]]` look like links; ⌘-click (Ctrl-click) opens one. */
function wikilinks(open: (target: string) => void) {
  const matcher = new MatchDecorator({ regexp: WIKILINK, decoration: Decoration.mark({ class: "cm-wikilink", attributes: { title: `${mod()}-click to open` } }) });
  const plugin = ViewPlugin.fromClass(
    class {
      decorations: DecorationSet;
      constructor(view: EditorView) {
        this.decorations = matcher.createDeco(view);
      }
      update(u: ViewUpdate) {
        this.decorations = matcher.updateDeco(u, this.decorations);
      }
    },
    { decorations: (v) => v.decorations },
  );
  const click = EditorView.domEventHandlers({
    mousedown(e, view) {
      if (!(e.metaKey || e.ctrlKey)) return false;
      const pos = view.posAtCoords({ x: e.clientX, y: e.clientY });
      if (pos === null) return false;
      const line = view.state.doc.lineAt(pos);
      for (const m of line.text.matchAll(WIKILINK)) {
        const from = line.from + (m.index ?? 0);
        if (pos >= from && pos <= from + m[0].length) {
          e.preventDefault();
          open(m[1]);
          return true;
        }
      }
      return false;
    },
  });
  return [plugin, click];
}

/** Completes `[[` with the names files can be linked by. */
function linkCompletion(names: () => { name: string; detail: string }[]) {
  return (ctx: CompletionContext): CompletionResult | null => {
    const m = ctx.matchBefore(/\[\[[^\]\n|#]*$/);
    if (!m) return null;
    return {
      from: m.from + 2,
      validFor: /^[^\]\n|#]*$/,
      options: names().map((n) => ({
        label: n.name,
        detail: n.detail,
        apply: (view: EditorView, _c: unknown, from: number, to: number) => {
          const closed = view.state.sliceDoc(to, to + 2) === "]]";
          view.dispatch({
            changes: { from, to: closed ? to + 2 : to, insert: `${n.name}]]` },
            selection: { anchor: from + n.name.length + 2 },
          });
        },
      })),
    };
  };
}

/** Marks the line a link pointed at, so it stands out where the editor opens. */
function arrivedAt(n: number) {
  return EditorView.decorations.of((v) => {
    const line = v.state.doc.line(Math.min(n, v.state.doc.lines));
    return Decoration.set([Decoration.line({ class: "cm-arrived" }).range(line.from)]);
  });
}

const theme = EditorView.theme({
  ".cm-arrived": {
    backgroundColor: "var(--primary-soft)",
    boxShadow: "inset var(--stroke-emphasis) 0 0 var(--primary-fill)",
  },
  "&": { height: "100%", fontSize: "15px", color: "var(--foreground)", backgroundColor: "var(--background)" },
  "&.cm-focused": { outline: "none" },
  ".cm-scroller": { overflow: "auto", fontFamily: "var(--font-sans)", lineHeight: "1.65" },
  ".cm-content": { maxWidth: "56rem", margin: "0 auto", padding: "28px 24px 40vh", caretColor: "var(--foreground)" },
  ".cm-cursor": { borderLeftColor: "var(--foreground)" },
  "&.cm-focused .cm-selectionBackground, .cm-selectionBackground, ::selection": {
    backgroundColor: "var(--primary-soft)",
  },
  ".cm-frontmatter, .cm-frontmatter *": {
    fontFamily: "var(--font-mono)", fontSize: "12.5px", fontWeight: "400", fontStyle: "normal",
    color: "var(--muted-foreground)", textDecoration: "none",
  },
  ".cm-codeblock": { fontFamily: "var(--font-mono)", fontSize: "13px", backgroundColor: "var(--accent)" },
  ".cm-fact": { textDecoration: "underline", textDecorationStyle: "dashed", textDecorationColor: "var(--muted-foreground)", textUnderlineOffset: "3px" },
  ".cm-wikilink": { color: "var(--small-primary)", textDecoration: "underline", textDecorationStyle: "dotted" },
  ".cm-specialChar": { color: "var(--danger-text)" },
  ".cm-tooltip": { backgroundColor: "var(--popover)", color: "var(--popover-foreground)", border: "var(--stroke-rule) solid var(--border)", borderRadius: "var(--radius)" },
  ".cm-tooltip-autocomplete ul li[aria-selected]": { backgroundColor: "var(--accent)", color: "var(--foreground)" },
  ".cm-completionDetail": { color: "var(--muted-foreground)", marginLeft: "8px", fontStyle: "normal" },
});

/**
 * A note read as the drawn note (Knowledge, Y-12 and Y-13): the text in the response role on the
 * reading measure, flush with the column it stands in, as tall as its text (the column scrolls).
 */
const flushLook = EditorView.theme({
  "&": { height: "auto", fontSize: "var(--type-response-size)", backgroundColor: "transparent" },
  ".cm-scroller": { overflow: "visible", fontFamily: "var(--type-response-family)", lineHeight: "var(--type-response-leading)" },
  ".cm-content": { maxWidth: "var(--type-measure)", margin: "0", padding: "0" },
  ".cm-line": { padding: "0" },
});

/** Whether the text takes edits. A compartment, so turning editing on or off keeps the text and its history. */
const writable = (readOnly: boolean) => [EditorState.readOnly.of(readOnly), EditorView.editable.of(!readOnly)];

/**
 * The Library's editor: CodeMirror 6 with the editor spike's rules. The document keeps the file's
 * own line ending, the text read back is exact, and a read-only file can't be changed.
 */
export function Editor({ ref, path, text, ending, readOnly, onChange, onSave, onOpenLink, linkNames, highlightLine, flush }: {
  ref: React.Ref<EditorHandle>;
  path: string;
  text: string;
  ending: string;
  readOnly: boolean;
  onChange: () => void;
  onSave: () => void;
  onOpenLink: (target: string) => void;
  linkNames: () => { name: string; detail: string }[];
  /** A line (from 1) to open at and mark, as a reference's anchor (plan 14 §12.5). */
  highlightLine?: number | null;
  /** The note's own look: response type on the reading measure, no padding, as tall as the text. */
  flush?: boolean;
}) {
  const host = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const editing = useRef(new Compartment());
  // The callbacks change on every render; the editor reads the latest through refs.
  const calls = useRef({ onChange, onSave, onOpenLink, linkNames });
  calls.current = { onChange, onSave, onOpenLink, linkNames };

  useEffect(() => {
    const state = docState(text, ending, [
      history(),
      drawSelection(),
      dropCursor(),
      highlightSpecialChars(),
      highlightSelectionMatches(),
      EditorView.lineWrapping,
      markdown({ base: markdownLanguage }),
      syntaxHighlighting(look),
      livePreview,
      wikilinks((target) => calls.current.onOpenLink(target)),
      autocompletion({ override: [linkCompletion(() => calls.current.linkNames())] }),
      keymap.of([
        { key: "Mod-s", run: () => (calls.current.onSave(), true), preventDefault: true },
        ...completionKeymap,
        ...defaultKeymap,
        ...historyKeymap,
        ...searchKeymap,
        indentWithTab,
      ]),
      ...(highlightLine ? [arrivedAt(highlightLine)] : []),
      editing.current.of(writable(readOnly)),
      // tabindex: the editable text is in the tab order already; saying so lets checkers see the
      // scrolling area is reachable by keyboard.
      EditorView.contentAttributes.of({ "aria-label": `Editing ${path}`, spellcheck: "true", tabindex: "0" }),
      EditorView.updateListener.of((u) => {
        if (u.docChanged) calls.current.onChange();
      }),
      theme,
      ...(flush ? [Prec.highest(flushLook)] : []),
    ]);
    const v = new EditorView({ state, parent: host.current! });
    view.current = v;
    if (highlightLine) {
      const line = v.state.doc.line(Math.min(highlightLine, v.state.doc.lines));
      v.dispatch({ effects: EditorView.scrollIntoView(line.from, { y: "start", yMargin: 24 }) });
    }
    return () => {
      v.destroy();
      view.current = null;
    };
    // A new document is a new editor: the path or the text it opened with. Writability is
    // switched in place (below), so the text typed so far and its undo history stay.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [path, ending, text, highlightLine, flush]);

  useEffect(() => {
    view.current?.dispatch({ effects: editing.current.reconfigure(writable(readOnly)) });
  }, [readOnly]);

  useImperativeHandle(ref, () => ({
    text: () => (view.current ? readBack(view.current.state) : text),
    replace(after: string) {
      const v = view.current;
      if (!v) return;
      const before = readBack(v.state);
      if (before === after) return;
      v.dispatch({ changes: minimalChange(before, after, v.state.lineBreak) });
    },
    focusAt(offset: number) {
      const v = view.current;
      if (!v) return;
      const pos = Math.min(toPosition(readBack(v.state), offset, v.state.lineBreak), v.state.doc.length);
      v.dispatch({ selection: { anchor: pos }, effects: EditorView.scrollIntoView(pos, { y: "start", yMargin: 24 }) });
      v.focus();
    },
  }), [text]);

  return <div ref={host} className={flush ? "selectable" : "selectable h-full min-h-0"} />;
}
