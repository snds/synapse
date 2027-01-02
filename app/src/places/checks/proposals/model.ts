// SY-52's words (Stage L items L7.1 and L7.3): the proposals in the growth loop, split into To
// review, On trial and Archived, and the "make this a skill" offers beside them. The service
// decides; these only say it.
import type { GrowthItem } from "@/generated/GrowthItem";
import type { GrowthStage } from "@/generated/GrowthStage";
import type { MakeSkillOffer } from "@/generated/MakeSkillOffer";
import { STEP_WORD, shortDay } from "../../../shared/review/growth.ts";
import { counted } from "../../../lib/remedy.ts";

export const STAGES: readonly GrowthStage[] = ["review", "trial", "archived"];
export const STAGE_WORD: Record<GrowthStage, string> = { review: "To review", trial: "On trial", archived: "Archived" };

/** One row of the list: an offer not drafted yet, or a proposal in the loop. */
export type Row =
  | { kind: "offer"; key: string; title: string; offer: MakeSkillOffer }
  | { kind: "proposal"; key: string; title: string; item: GrowthItem; offer?: MakeSkillOffer };

/**
 * The rows of each stage. An offer not yet drafted waits to review, first; a drafted one is its
 * proposal's row, marked as a make-skill.
 */
export function rowsByStage(items: readonly GrowthItem[], offers: readonly MakeSkillOffer[]): Record<GrowthStage, Row[]> {
  const byProposal = new Map(offers.filter((o) => o.proposal).map((o) => [o.proposal!, o]));
  const out: Record<GrowthStage, Row[]> = { review: [], trial: [], archived: [] };
  for (const o of offers.filter((o) => o.state === "new")) out.review.push({ kind: "offer", key: o.key, title: o.title, offer: o });
  for (const item of items) {
    const offer = byProposal.get(item.id);
    out[item.stage].push({ kind: "proposal", key: item.id, title: offer?.title ?? item.title, item, offer });
  }
  // A drafted make-skill leads the proposals to review, as the one decision waiting.
  out.review.sort((a, b) => rank(a) - rank(b));
  return out;
}

const rank = (r: Row) => (r.kind === "proposal" && r.offer ? 0 : r.kind === "offer" ? 1 : 2);

const CLASS_WORD: Record<string, string> = { rule: "Rule", spoke: "Skill", hub: "Skill", route: "Route", detector: "Check", knowledge: "Note", preference: "Preference" };

/** A row's meta line: `Make this a skill // 4 sessions`, `Rule // ends 22 Nov`, `Archive what it replaced`. */
export function rowMetaOf(r: Row): string {
  if (r.kind === "offer") return `Make this a skill · ${counted(r.offer.seen.length, "session")}`;
  if (r.offer) return r.item.stage === "trial" && r.item.ends ? `Make this a skill · ends ${shortDay(r.item.ends)}` : "Make this a skill · drafted";
  const parts: string[] = [];
  if (r.item.step) parts.push(STEP_WORD[r.item.step]);
  else if (r.item.class) parts.push(CLASS_WORD[r.item.class] ?? "Change");
  if (r.item.stage === "trial" && r.item.ends) parts.push(`ends ${shortDay(r.item.ends)}`);
  return parts.join(" · ");
}

const OUTCOME: Record<string, string> = { holds: "Holds", regressed: "Regressed", dead: "Never used", undone: "Undone", dismissed: "Turned down", applied: "Applied" };

/** A row's status: `Review` while it waits, `Day 9 of 14` on trial, the verdict once archived. */
export function rowStatusOf(r: Row): string {
  if (r.kind === "offer") return r.offer.gathering ? "Drafting" : "Review";
  const i = r.item;
  if (i.stage === "trial") return i.day && i.of ? `Day ${i.day} of ${i.of}` : "On trial";
  if (i.stage === "archived") return (i.outcome && OUTCOME[i.outcome]) ?? "Archived";
  return "Review";
}

/** The skill's name from its file: `03-skills/release-notes/SKILL.md` → `release-notes`. */
export function skillName(path: string): string {
  const parts = path.split("/");
  return parts.length > 1 && /^SKILL\.md$/i.test(parts[parts.length - 1]) ? parts[parts.length - 2] : parts[parts.length - 1];
}

/** The needs-you block's sentence: what was seen, and what is ready. */
export function needsYouBody(o: MakeSkillOffer): string {
  if (o.draft) return `${o.summary} Synapse drafted a ${skillName(o.draft.path)} skill and a test.`;
  if (o.gathering) return `${o.summary} Synapse is drafting the skill.`;
  return o.summary;
}

/** The line under the evidence: `Each time: Read a.md, Edit b.md.` with `#` as `N`. */
export function eachTime(steps: readonly string[]): string {
  return `Each time: ${steps.map((s) => s.replaceAll("#", "N")).join(", ")}.`;
}

/** `2026-11-03` as `3 Nov`. */
export const seenDay = shortDay;

/** The window in words, from today: `14 days, ends 29 Nov`. */
export function windowWords(days: number, today: Date): string {
  const end = new Date(Date.UTC(today.getUTCFullYear(), today.getUTCMonth(), today.getUTCDate() + days));
  return `${days} days, ends ${shortDay(end.toISOString().slice(0, 10))}`;
}

/** The first lines of a draft, for the block beside the evidence. */
export function draftHead(text: string, lines = 12): string {
  const all = text.split("\n");
  return all.length > lines ? `${all.slice(0, lines).join("\n")}\n…` : text;
}
