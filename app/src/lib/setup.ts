/**
 * Workspace setup (D146): the service's `setup` answer, and the doctor's read-only report read
 * into lines, each tied to the installer that fixes it when the line names one.
 */

export type SetupStatus = {
  declared: boolean;
  installers: string[];
  pin: { pinned: string | null; checkout: string | null; branch: string | null; main: string | null; pinned_on_main: boolean | null };
  last_scheduled: string | null;
};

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
