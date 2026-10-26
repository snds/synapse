/**
 * Workspace setup (D147): the service's `setup` answer, previews and runs, and the doctor's
 * read-only report read into lines, each tied to the installer that fixes it when it names one.
 */

export type SetupRequest = {
  id: string; installer: string; arg: string | null; action: "install" | "uninstall"; why: string; from: string;
  created: number; state: "waiting" | "applied" | "nothing" | "refused" | "dismissed"; note: string | null;
};
export type SetupPermission = { installer: string; fingerprint: string; granted: number };
export type SetupRun = { at: number; label: string; by: "person" | "standing"; request: string | null; exit_code: number; ok: boolean; output: string };
export type SetupPlan = { label: string; action: string; changes: boolean; risk: "backed-up" | "walls"; plan_sha: string | null; text: string };

export type SetupStatus = {
  declared: boolean;
  /** The workspace's installers take approvals from the app (D147). */
  approvals: boolean;
  installers: string[];
  pin: { pinned: string | null; checkout: string | null; branch: string | null; main: string | null; pinned_on_main: boolean | null };
  last_scheduled: string | null;
  fingerprint: string | null;
  requests: SetupRequest[];
  permissions: SetupPermission[];
  runs: SetupRun[];
};

/** What to preview: an installer, its argument and the action. */
export type SetupTarget = { name: string; arg?: string; action?: "install" | "uninstall"; request?: string };

/** A standing permission holds only for the installer scripts it was given for. */
export function permissionHolds(p: SetupPermission, fingerprint: string | null): boolean {
  return !!fingerprint && p.fingerprint === fingerprint;
}

/** Requests waiting for you first, then the rest, newest first within each. */
export function orderRequests(rs: SetupRequest[]): SetupRequest[] {
  return [...rs].sort((a, b) => Number(b.state === "waiting") - Number(a.state === "waiting") || b.created - a.created);
}

export type DoctorLine = {
  level: "drift" | "failed" | "missing" | "note" | "repaired" | "info";
  text: string;
  /** The installer the line says to run, with its argument. */
  installer?: { action: "install" | "uninstall"; name: string; arg?: string };
};

const LEVELS: [RegExp, DoctorLine["level"]][] = [
  [/^DRIFT\b/, "drift"],
  [/^REPAIR FAILED\b|^FATAL\b/, "failed"],
  [/^MISSING\b/, "missing"],
  [/^NOTE\b/, "note"],
  [/^REPAIRED\b/, "repaired"],
];

/** The doctor's report, one entry per non-empty line, problems first in the order printed. */
export function parseDoctor(stdout: string): DoctorLine[] {
  const lines = stdout
    .split("\n")
    .map((l) => l.trim())
    .filter(Boolean)
    .map((text): DoctorLine => {
      const level = LEVELS.find(([re]) => re.test(text))?.[1] ?? "info";
      const m = /--(install|uninstall)-([a-z][a-z-]*)(?:=([A-Za-z0-9._:-]+))?/.exec(text);
      const installer = m ? { action: m[1] as "install" | "uninstall", name: m[2], ...(m[3] ? { arg: m[3] } : {}) } : undefined;
      return installer ? { level, text, installer } : { level, text };
    });
  const rank = { failed: 0, missing: 1, drift: 2, note: 3, repaired: 4, info: 5 } as const;
  return lines.map((l, i) => [l, i] as const).sort((a, b) => rank[a[0].level] - rank[b[0].level] || a[1] - b[1]).map(([l]) => l);
}

/** Where the pinned rules stand against the checkout and the remote default branch. */
export function pinState(p: SetupStatus["pin"]): { tone: "ok" | "warn" | "info"; text: string } {
  const short = (s: string | null) => (s ? s.slice(0, 7) : "none");
  if (!p.pinned) return { tone: "warn", text: "Nothing is pinned on this device, so hooks heal from nothing. Run the pin installer to adopt the rules." };
  if (p.pinned_on_main === false) {
    return { tone: "warn", text: `The pinned rules (${short(p.pinned)}) come from a commit that isn't on the main branch. Pin a main commit once its changes merge.` };
  }
  if (p.checkout && p.pinned !== p.checkout) {
    return { tone: "info", text: `The checkout (${short(p.checkout)}${p.branch ? ` on ${p.branch}` : ""}) differs from the pinned rules (${short(p.pinned)}). The pin installer adopts the checkout's.` };
  }
  return { tone: "ok", text: `The pinned rules match the checkout (${short(p.pinned)}).` };
}
