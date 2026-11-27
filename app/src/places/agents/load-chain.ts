// What an agent app loads in a folder, as rows to draw (pi-desktop teardown, "What the agent loads"
// chain). Pure, so the words and bars are tested without a screen.
import type { LoadChain } from "../../generated/LoadChain.ts";
import type { LoadedFile } from "../../generated/LoadedFile.ts";

/** The workspace harness's estimate: bytes / 4, rounded up (never under-counted). */
export const tokensOf = (bytes: number) => Math.ceil(bytes / 4);

export const tokenWords = (bytes: number) => `${tokensOf(bytes).toLocaleString("en-US")} tokens`;

/** What a row's bar shows: against the file's limit, or its share of the whole chain. */
export type Bar = { value: number; max: number; tone: "budget" | "neutral"; label: string };

export type ChainRow = {
  key: string;
  path: string;
  /** Where it comes from and what it costs, in a few words. */
  meta: string;
  bar: Bar | null;
  /** The one thing to know when the agent doesn't read all of it. */
  flag: { words: string; tone: "warning" | "neutral" } | null;
  imports: { path: string; words: string }[];
};

const kb = (bytes: number) => `${(bytes / 1024).toFixed(bytes < 10_240 ? 1 : 0)} KB`;

/** A file's own bytes plus what its imports add for the first time. */
const withImports = (f: LoadedFile) => f.loaded_bytes + f.imports.reduce((n, m) => n + (m.counted ? 0 : m.bytes ?? 0), 0);

function bar(f: LoadedFile, total: number): Bar | null {
  if (f.limit_bytes) {
    const shared = f.limit_shared ? " (shared by every folder)" : "";
    return { value: Math.min(f.bytes, f.limit_bytes), max: f.limit_bytes, tone: "budget", label: `${kb(f.bytes)} of its ${kb(f.limit_bytes)} limit${shared}` };
  }
  const own = withImports(f);
  if (!own || !total) return null;
  const share = Math.round((own / total) * 100);
  return { value: own, max: total, tone: "neutral", label: `${share}% of what it loads` };
}

function flag(f: LoadedFile): ChainRow["flag"] {
  if (f.replaced_by) return { words: `Replaced by ${f.replaced_by}`, tone: "neutral" };
  if (f.counted) return { words: "Already loaded above", tone: "neutral" };
  if (f.cut) return { words: `Cut off: reads ${kb(f.loaded_bytes)} of ${kb(f.bytes)}`, tone: "warning" };
  return null;
}

export function rowsOf(chain: LoadChain): ChainRow[] {
  return chain.files.map((f, i) => ({
    key: `${i}:${f.path}`,
    path: f.path,
    meta: [
      f.level === "user" ? "The app's own" : f.folder === "." ? "Workspace root" : f.folder,
      tokenWords(f.loaded_bytes),
      withImports(f) > f.loaded_bytes && `${tokenWords(withImports(f) - f.loaded_bytes)} imported`,
    ].filter(Boolean).join(" // "),
    bar: f.replaced_by || f.counted ? null : bar(f, chain.loaded_bytes),
    flag: flag(f),
    imports: f.imports.map((m) => ({
      path: m.path,
      words: m.bytes === null ? "Not there" : m.counted ? "Already loaded" : tokenWords(m.bytes),
    })),
  }));
}

/** The chain in one line: what it costs before the person types. Cuts have their own banner. */
export const headline = (chain: LoadChain) => `${tokenWords(chain.loaded_bytes)} before the first message`;

/** The folders a person can ask about: the root, then each project's folder, once each. */
export function folderChoices(projectPaths: string[]): { value: string; label: string }[] {
  const folders = [...new Set(projectPaths.map((p) => p.split("/").slice(0, -1).join("/")).filter(Boolean))].sort();
  return [{ value: ".", label: "Workspace root" }, ...folders.map((f) => ({ value: f, label: f }))];
}
