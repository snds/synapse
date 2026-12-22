// How the shell starts a new skill. The sidebar's "New skill" button, the phone's create button and
// quick create all read this file. The service's `scaffold` writes it (lib/make.ts).
import { useCallback, useSyncExternalStore } from "react";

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
