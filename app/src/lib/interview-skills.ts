// The skills drafted from the interview's answers (X16 fixes): what the agent drafted last and
// what the person dropped, kept in this window's storage beside the interview so "Save and exit"
// comes back to them. The kept ones go to `interview_plan` as `skills`. No imports but types, so
// `npm test` runs it directly.
import type { DraftedSkill } from "./skill-draft.ts";

export type KeptSkills = { skills: DraftedSkill[]; dropped: string[] };

const STORE = "sy.interview.skills.v1";
const EMPTY: KeptSkills = { skills: [], dropped: [] };

export function loadSkills(storage: Pick<Storage, "getItem"> | undefined): KeptSkills {
  try {
    const v = JSON.parse(storage?.getItem(STORE) ?? "null") as KeptSkills | null;
    return v && Array.isArray(v.skills) && Array.isArray(v.dropped) ? v : EMPTY;
  } catch {
    return EMPTY;
  }
}

export function saveSkills(storage: Pick<Storage, "setItem"> | undefined, k: KeptSkills): void {
  try {
    storage?.setItem(STORE, JSON.stringify(k));
  } catch {
    // Not kept: the setup is built without them.
  }
}

/** The drafted skills the person hasn't dropped. */
export const kept = (k: KeptSkills): DraftedSkill[] => k.skills.filter((s) => !k.dropped.includes(s.name));

/** `interview_plan`'s `skills`, when any are kept. */
export const skillsParam = (k: KeptSkills): { skills?: DraftedSkill[] } => (kept(k).length > 0 ? { skills: kept(k) } : {});
