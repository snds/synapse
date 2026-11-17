// The growth loop's words for a proposal (Stage L item L7.1, SY-52): where it stands in
// propose → apply on trial → archive, and which follow-up it is. The service places each proposal
// (`growth`); these only say it.
import type { GrowthItem } from "@/generated/GrowthItem";
import type { GrowthStep } from "@/generated/GrowthStep";

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/** `2026-11-22` as `22 Nov`, as SY-52 draws a window's end. */
export function shortDay(day: string): string {
  const [, m, d] = day.split("-").map(Number);
  return m && d ? `${d} ${MONTHS[m - 1]}` : day;
}

const OUTCOME: Record<string, string> = {
  holds: "Holds",
  regressed: "Regressed",
  dead: "Never used",
  undone: "Undone",
  dismissed: "Rejected",
  applied: "Applied",
};

/** A row's status in the loop: `Day 9 of 14` on trial, the verdict once archived, none while it waits. */
export function loopStatus(item: GrowthItem | undefined): string | undefined {
  if (!item) return undefined;
  if (item.stage === "trial" && item.day && item.of) return `Day ${item.day} of ${item.of}`;
  if (item.stage === "archived" && item.outcome) return OUTCOME[item.outcome] ?? undefined;
  return undefined;
}

export const STEP_WORD: Record<GrowthStep, string> = {
  keep: "Keep",
  archive: "Archive what it replaced",
  revert: "Revert",
  retire: "Retire, never used",
};

/** A row's facts from the loop: the follow-up it is, and when its trial ends. */
export function loopFacts(item: GrowthItem | undefined): string[] {
  if (!item) return [];
  const out: string[] = [];
  if (item.step) out.push(STEP_WORD[item.step]);
  if (item.stage === "trial" && item.ends) out.push(`ends ${shortDay(item.ends)}`);
  return out;
}

/** The loop's items by proposal id. */
export const byId = (items: readonly GrowthItem[] | undefined) => new Map((items ?? []).map((i) => [i.id, i]));
