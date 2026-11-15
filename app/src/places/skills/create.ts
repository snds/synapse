// Whether a new skill can be made from the app, and how the shell starts one (the app spec's
// gap 6). The sidebar's "New skill" button, the phone's create button and quick create all read
// this file, so they appear together on the day creating a skill is real.
//
// The service has no call that writes a new SKILL.md yet (`save` refuses a file that isn't there,
// sy-write's editor.rs). So in the app `canCreateSkill` is false and no "New skill" control is
// drawn. In the browser the sample answers `skill_create` (`sampleOnly`, as other screens whose
// data comes later do), so the form drawn on Mobile / 07 and Desktop / 05 can be built, checked
// and pictured. When the service gains the call, this becomes true in the app too.
import { useCallback, useSyncExternalStore } from "react";
import { SOURCE } from "@/lib/engine";

/** True where something answers `skill_create`: today, only the browser's sample. */
export const canCreateSkill: boolean = SOURCE === "sample";

// The form is one layer for the whole app (the shell draws it), opened from any of its ways in.
let open = false;
const listeners = new Set<() => void>();
const tell = () => listeners.forEach((l) => l());
const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => void listeners.delete(l);
};

/** Opens or closes the New skill form. */
export function setNewSkillOpen(next: boolean): void {
  if (open === next) return;
  open = next;
  tell();
}

/** Whether the New skill form is open. */
export function useNewSkillOpen(): boolean {
  return useSyncExternalStore(subscribe, () => open, () => false);
}

/** Starts a new skill: opens the form. */
export function useNewSkill(): () => void {
  return useCallback(() => setNewSkillOpen(true), []);
}
