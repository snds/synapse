/**
 * The routing suite as part of the one Health scan (D134, D276; Sean, 2026-11-21: one button,
 * then the decisions that need you). "Check again" re-reads the workspace, then runs the suite;
 * each family with a gate failure comes back as one of Health's issues, a decision for a person.
 */

/** What `routing_test` answers, as far as the scan reads it. */
export type RoutingRun = {
  when: string;
  status: "pass" | "warn" | "fail";
  failed: number;
  warned: number;
  accepted: number;
  metric: { metric: number; name: string; passed: boolean; short: string[] };
  issues: { check: string }[];
};

/** The scan's words on the suite, or none when it has nothing for a person (passed, or warnings only). */
export function routingWords(run: RoutingRun): string | null {
  const n = run.issues.length;
  if (n === 0) return null;
  return `Routing: ${n} ${n === 1 ? "decision needs" : "decisions need"} you (${run.failed} ${run.failed === 1 ? "request goes" : "requests go"} to the wrong skill or none). They're in Checks.`;
}
