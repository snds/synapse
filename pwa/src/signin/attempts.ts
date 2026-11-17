// The attempt limit on this phone (LS16). The relay counts what reaches it: a refused kit, a single
// sign-on that didn't pass. A kit typed wrong never leaves the phone, so the page counts those
// here, with the relay's numbers: ten failures within fifteen minutes lock it for fifteen minutes.
// Kept in the page's own storage; where that is blocked, only the relay's count applies.
export const FAILS = 10;
export const LOCK_MS = 15 * 60_000;
const SLOT = "sy-signin-fails";

export type Store = { get(): number[]; set(v: number[]): void };

export function localStore(): Store {
  return {
    get() {
      try {
        const v = JSON.parse(localStorage.getItem(SLOT) ?? "[]");
        return Array.isArray(v) ? v.filter((x) => typeof x === "number") : [];
      } catch {
        return [];
      }
    },
    set(v) {
      try {
        localStorage.setItem(SLOT, JSON.stringify(v));
      } catch {
        // Storage blocked: the relay's count still applies.
      }
    },
  };
}

/** Counts one failure at `now`. */
export function fail(s: Store, now = Date.now()): void {
  s.set([...s.get().filter((t) => now - t < LOCK_MS), now].slice(-FAILS));
}

/** Milliseconds until the page unlocks; 0 when it isn't locked. Ten failures within the window
 * lock it for the whole lock time from the tenth. */
export function lockedFor(s: Store, now = Date.now()): number {
  const all = s.get();
  if (all.length < FAILS) return 0;
  const last = all[all.length - 1];
  if (last - all[all.length - FAILS] >= LOCK_MS) return 0;
  return Math.max(0, last + LOCK_MS - now);
}

/** Failures left before it locks. */
export function left(s: Store, now = Date.now()): number {
  if (lockedFor(s, now) > 0) return 0;
  return Math.max(0, FAILS - s.get().filter((t) => now - t < LOCK_MS).length);
}
