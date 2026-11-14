// Every kind of peek, found by glob: each `places/<place>/peek.tsx` exports its own kinds, so a
// lane adds one (ask, session, rule, loadset, find) by writing that file alone. This is the one
// place shared code reaches into the places.
/// <reference types="vite/client" />
import type { PeekKind } from "./kinds";

const files = import.meta.glob<{ default: PeekKind[] }>("../../places/*/peek.tsx", { eager: true });

function collect(): Map<string, PeekKind> {
  const all = new Map<string, PeekKind>();
  for (const [file, mod] of Object.entries(files))
    for (const k of mod.default ?? []) {
      if (!/^[a-z][a-z0-9-]*$/.test(k.kind)) throw new Error(`${file}: a peek's kind is one lowercase word, not "${k.kind}"`);
      if (all.has(k.kind)) throw new Error(`${file}: the peek kind "${k.kind}" is declared twice`);
      all.set(k.kind, k);
    }
  return all;
}

export const PEEK_KINDS: ReadonlyMap<string, PeekKind> = collect();
