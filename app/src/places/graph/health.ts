// What the clean-up scan says of one file, in the words the graph's sheet uses. Pure, so `npm test` covers it.
import type { CleanupScan } from "../../generated/CleanupScan";

const FIX: Record<string, string> = { archive: "Archive or keep it", combine: "Combine them", move: "Move it", trim: "Move its history", relink: "Fix the link", sources: "Open Sources" };

export function nodeCleanup(scan: CleanupScan | undefined, path: string): { group: string; title: string; fix: string } | undefined {
  const f = scan?.findings.find((x) => x.path === path && !x.kept);
  if (!f) return undefined;
  return { group: f.group, title: f.group === "orphan" ? `Nothing links here · ${f.detail}` : f.detail, fix: f.held ? `Held back: ${f.held}` : FIX[f.remedy.kind] };
}
