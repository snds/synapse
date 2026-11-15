// First run (the briefs' Y-35): when this device should be shown "Connect your agents." once. Plain
// functions, so `npm test` checks the rule without a browser; the shell's hook feeds them.

/** The device-scoped preference that remembers the step was answered (connected, or "Not now"). */
export const ONBOARDING_KEY = "onboarding.agents";

export type FirstRunFacts = {
  /** The workspace has been read once, well. */
  read: boolean;
  /** This device already answered the step. Undefined while the preferences are being read. */
  answered: boolean | undefined;
  /** Agent apps found on this computer. Undefined while they are being looked for. */
  found: number | undefined;
  /** Config files that hold this app's entries. Undefined while they are being read. */
  placed: number | undefined;
};

/**
 * True when this device should see the first-run step now: once, after the first good read, when
 * agent apps are found and none has this app's entries yet. Anything still being read is a no.
 */
export function shouldShowFirstRun(f: FirstRunFacts): boolean {
  return f.read && f.answered === false && (f.found ?? 0) > 0 && f.placed === 0;
}
