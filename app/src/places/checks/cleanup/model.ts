// SY-53's words and the ticks (Stage L item L6.10, D264). Pure, so `npm test` covers them.
import type { CleanupFinding } from "@/generated/CleanupFinding";
import type { CleanupGroup } from "@/generated/CleanupGroup";
import type { CleanupScan } from "@/generated/CleanupScan";
import type { CleanupSettle } from "@/generated/CleanupSettle";

/** What `cleanup_scan` answers: the scan, the archive folder, and the import's unsure items. */
export type CleanupView = {
  scan: CleanupScan;
  archive: string;
  holding?: { id: string; unsure: number; settle: CleanupSettle[] };
};

const plural = (n: number, one: string, many: string) => `${n.toLocaleString("en-GB")} ${n === 1 ? one : many}`;

/** Bytes as the screen writes them: `48 KB`, `0 KB`, `1.2 MB`. */
export function size(bytes: number): string {
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${Math.ceil(bytes / 1024).toLocaleString("en-GB")} KB`;
}

/** The overline over the result: `Scan finished 07:02 // 1,284 files checked`. */
export function finishedWords(scan: CleanupScan): string {
  const at = new Date(scan.finished);
  const clock = Number.isNaN(at.getTime()) ? "" : ` ${at.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" })}`;
  return `Scan finished${clock} // ${plural(scan.files, "file", "files")} checked`;
}

/** The result in large type: how many items the ticks archive. */
export function resultWords(n: number): string {
  if (n === 0) return "Nothing is ticked to remove";
  return `${plural(n, "item is", "items are")} safe to remove`;
}

/** What archiving the ticked items frees. */
export function freesWords(bytes: number, tokens: number): string {
  if (tokens > 0) return `Frees ${size(bytes)} and about ${tokens.toLocaleString("en-GB")} tokens at every session start.`;
  return `Frees ${size(bytes)}.`;
}

/** The one primary button. */
export function archiveLabel(n: number): string {
  return `Archive ${plural(n, "item", "items")}`;
}

/** A group row's status: `5 // 48 KB`. */
export function groupStatus(g: CleanupGroup): string {
  return `${g.count} // ${size(g.bytes)}`;
}

/** A finding's name on its row: a skill's folder name, else the file name. */
export function itemName(f: CleanupFinding): string {
  if (f.kind === "link") return f.path.split("/").pop() ?? f.path;
  const parts = f.path.split("/");
  if (parts[parts.length - 1] === "SKILL.md" && parts.length > 1) return parts[parts.length - 2];
  return parts[parts.length - 1];
}

/** A held-back item's line: `Held back: decisions-2025.md. 2 batons still link to it.` */
export function heldWords(f: CleanupFinding): string {
  return `Held back: ${itemName(f)}. ${f.held ?? ""}${f.held && !f.held.endsWith(".") ? "." : ""}`;
}

/** A finding the one step can archive: an archive with nothing holding it back, not kept. */
export function tickable(f: CleanupFinding): boolean {
  return f.remedy.kind === "archive" && !f.held && !f.kept;
}

/** What is ticked when the scan arrives: the safe items. */
export function initialTicks(scan: CleanupScan): Set<string> {
  return new Set(scan.findings.filter((f) => f.safe).map((f) => f.id));
}

/** A group's box: all its tickable items ticked, some, or none. */
export function groupTick(ticks: Set<string>, group: string, findings: CleanupFinding[]): boolean | "some" {
  const mine = findings.filter((f) => f.group === group && tickable(f));
  const on = mine.filter((f) => ticks.has(f.id)).length;
  if (on === 0) return false;
  return on === mine.length ? true : "some";
}

/** Ticks or unticks every tickable item of a group. A kept item stays kept. */
export function tickGroup(ticks: Set<string>, group: string, findings: CleanupFinding[], on: boolean): Set<string> {
  const next = new Set(ticks);
  for (const f of findings.filter((x) => x.group === group && tickable(x))) {
    if (on) next.add(f.id);
    else next.delete(f.id);
  }
  return next;
}

/** The ticked findings, and what archiving them frees. */
export function chosen(ticks: Set<string>, findings: CleanupFinding[]) {
  const list = findings.filter((f) => ticks.has(f.id) && tickable(f));
  return {
    list,
    bytes: list.reduce((n, f) => n + f.bytes, 0),
    tokens: list.reduce((n, f) => n + f.start_tokens, 0),
  };
}

/** The action a finding offers in the group's list, when it isn't archived in the one step. */
export function actionLabel(f: CleanupFinding): string | null {
  switch (f.remedy.kind) {
    case "combine":
      return "Combine";
    case "move":
      return "Move";
    case "trim":
      return "Move history";
    case "relink":
      return f.remedy.to ? "Fix link" : "Unlink";
    case "sources":
      return "Open";
    default:
      return null;
  }
}

/** The group a link names, else the first. */
export function openGroup(groups: CleanupGroup[], key?: string): CleanupGroup | undefined {
  return groups.find((g) => g.key === key) ?? groups[0];
}

/** The import's suggestions, in words: `3 unsure items from the import look dead`. */
export function settleWords(n: number): string {
  return `${plural(n, "unsure item", "unsure items")} from the import ${n === 1 ? "looks" : "look"} dead`;
}
