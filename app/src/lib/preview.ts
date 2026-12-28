// Preview and write (Stage L item L6.7; SY-87, SY-88): the words the preview and the done screen
// show, from the engine's own shapes (sy_plan::preview). No imports but types, so `npm test` runs
// it directly.
import type { Fetched } from "../generated/Fetched.ts";
import type { ItemKey } from "../generated/ItemKey.ts";
import type { Placement } from "../generated/Placement.ts";
import type { PreviewRow } from "../generated/PreviewRow.ts";
import type { SkillFit } from "../generated/SkillFit.ts";

/** One catalog item as the service names it. */
export const keyOf = (p: { source: string; path: string }): ItemKey => ({ source: p.source, path: p.path });

/** A key as one string, for sets and React keys. */
export const keyId = (k: ItemKey): string => `${k.source}/${k.path}`;

/** The items to keep: every placement but the dropped ones. */
export function kept(placements: Placement[], dropped: ReadonlySet<string>): ItemKey[] {
  return placements.map(keyOf).filter((k) => !dropped.has(keyId(k)));
}

/** The placements whose files have to be fetched (copies); links are read in place. */
export const copiesOf = (placements: Placement[]): Placement[] => placements.filter((p) => p.mode === "copy");

const NOTE = /^04-preferences\/skills\/([^/]+)\.md$/;

/** The skill a row's note is for (D291), or null for any other row. */
export const notedSkill = (r: PreviewRow): string | null => NOTE.exec(r.path)?.[1] ?? null;

/** The fits to write: all but the ones left out. */
export const keptFits = (fits: SkillFit[], without: ReadonlySet<string>): SkillFit[] => fits.filter((f) => !without.has(f.skill));

/** Each group's heading (SY-87). */
export const GROUP_TITLE: Record<string, string> = {
  contract: "Contract and context",
  skills: "Skills",
  connectors: "Connectors and checks",
};

/** The badge in the licence column: a catalog item's licence, else "Yours". */
export const badgeOf = (r: PreviewRow): string => (r.origin === "catalog" || r.origin === "link" ? (r.licence ?? "No licence") : "Yours");

/** Where a row came from, in words. */
export function fromOf(r: PreviewRow): string {
  if (r.origin === "link") return `${r.from} · linked, nothing written`;
  return r.from;
}

/** The pane's header: the file, then what it is. */
export function paneLabel(r: PreviewRow): string {
  const what = r.origin === "catalog" ? `${r.from}${r.commit ? ` @ ${r.commit.slice(0, 7)}` : ""}` : r.origin === "default" ? "Synapse default" : r.origin === "link" ? "Linked" : "Yours";
  return `${r.lead || r.path} · ${what}`;
}

/** A count in words: `1 file`, `41 files`. */
export const files = (n: number): string => `${n} ${n === 1 ? "file" : "files"}`;

/** The line under the title. */
export function summary(total: number, dest: string, git: boolean): string {
  const where = dest.trim() ? ` at ${dest.trim()}` : "";
  return `${files(total)}, in a new ${git ? "git repo" : "folder"}${where}. Select a file to read it.`;
}

/** The fetch's progress line, while it runs and after. */
export function fetchLine(done: Fetched[], total: number, current?: string): string {
  const failed = done.filter((f) => f.state === "failed").length;
  if (done.length < total) return `Getting ${done.length + 1} of ${total}${current ? `: ${current}` : ""}`;
  if (failed === 0) return `${total} ${total === 1 ? "item" : "items"} from the catalog, ready`;
  return `${total - failed} of ${total} ready · ${failed} will be linked instead`;
}

/** A folder for the new workspace must be a full path. */
export const isFullPath = (s: string): boolean => /^(\/|[A-Za-z]:[\\/])/.test(s.trim());

/** The done screen's footer: where it went, its first commit, how many files. */
export function writtenLine(dest: string, commit: string | undefined, count: number | undefined): string {
  return [`Written to ${dest}`, commit ? `first commit ${commit.slice(0, 7)}` : "", count !== undefined ? files(count) : ""].filter(Boolean).join(" · ");
}
