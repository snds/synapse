// First run (the briefs' Y-35): whether the app opens on `/welcome` instead of the Overview.
// The shell asks before it draws. The first-run steps are not built yet, so the answer is no;
// the slice that builds them decides here, from what the device remembers (`onboarding.agents`).

/** True when this device should see the first-run steps now. */
export function shouldShowFirstRun(): boolean {
  return false;
}
