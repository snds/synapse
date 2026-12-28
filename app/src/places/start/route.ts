// Starting a workspace (Stage L item L6.6): `/start`, a full window outside the shell. The welcome
// (SY-80) by default; `view=kits` is the nine starter kits (SY-85), `view=blank` the blank
// workspace's skeleton (SY-86), and `view=preview&pick=<kit id or blank>` the step after a pick.
// The interview (L6.2): `view=interview` asks the script (SY-82), `view=setup` shows what the answers
// built (SY-84), and `view=preview&pick=interview` names and writes it.
// Research my public work (L6.3): `view=research` (SY-83), between the interview and its setup.
// Preview and write (L6.7): `view=preview` is SY-87, every file it will write; `view=done` is SY-88,
// with where it was written (`dest`), its first commit and how many files.
import { oneOf, type Raw } from "../../shared/search-params.ts";

export const PATH = "/start";

export const VIEWS = ["kits", "blank", "preview", "interview", "setup", "research", "done"] as const;
export type View = (typeof VIEWS)[number];

export type Search = { view?: View; pick?: string; dest?: string; commit?: string; files?: number };

/** A pick is a short id: lowercase letters, digits and hyphens. */
const pickOf = (v: unknown): string | undefined => (typeof v === "string" && /^[a-z0-9-]{1,40}$/.test(v) ? v : undefined);

/** Where the workspace was written: a full path, one line. */
const destOf = (v: unknown): string | undefined => (typeof v === "string" && /^(\/|[A-Za-z]:[\\/])/.test(v) && v.length <= 1024 && !/[\n\r]/.test(v) ? v : undefined);
/** A commit id, short or full. */
const commitOf = (v: unknown): string | undefined => (typeof v === "string" && /^[0-9a-f]{7,64}$/.test(v) ? v : undefined);
const countOf = (v: unknown): number | undefined => {
  const n = typeof v === "number" ? v : typeof v === "string" ? Number(v) : NaN;
  return Number.isInteger(n) && n >= 0 && n < 1_000_000 ? n : undefined;
};

export const validateSearch = (s: Raw): Search => ({
  // The kits' address before they were called kits.
  view: s.view === "personas" ? "kits" : oneOf(s.view, VIEWS),
  pick: pickOf(s.pick),
  ...(destOf(s.dest) ? { dest: destOf(s.dest) } : {}),
  ...(commitOf(s.commit) ? { commit: commitOf(s.commit) } : {}),
  ...(countOf(s.files) !== undefined ? { files: countOf(s.files) } : {}),
});

/** The shell draws no chrome on these addresses: the workspace doesn't exist yet. */
export const isStart = (pathname: string): boolean => pathname === PATH;
