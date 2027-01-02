// What agents ask of you that can wait (the approved Overview, 2027-01-01, decision 10): one list
// of changes to files, setup changes and runs held for your decision, newest first. The agent
// writes what it asks and why; the app adds only what a person would want warned about. What runs
// out (a call, a paused write) is not here: it stands at the top of Needs you (needs-you.ts).
//
// Requests go to Warpcore later. To take them out: this file, places/asks, its route, and the
// Overview's one section. No React and no engine call, so `npm test` runs it directly.
import { waitingOnYou, type Run } from "./needs-you.ts";

/** Who asked for a change and in what words, as the service keeps it. */
export type Asked = { by?: string; title?: string; why?: string };

/** A saved change, as far as asking goes. */
export type Change = {
  id: string;
  title: string;
  why: string;
  created: string;
  state?: string;
  files: string[];
  asked?: Asked;
  proposed_with?: { parts: { title: string }[] };
};

/** A setup change an agent asked for. */
export type Setup = { id: string; installer: string; arg?: string | null; action?: string; why: string; from: string; created: number; state: string };

export type Ask = {
  /** What the address calls it: `change:<id>`, `setup:<id>` or `run:<id>`. */
  key: string;
  kind: "change" | "setup" | "run";
  id: string;
  title: string;
  why: string;
  /** The agent app that asked, as its surface id; null when it gave no name. */
  by: string | null;
  /** When, in milliseconds. */
  at: number;
  /** What to warn about, in the words of the list's small line. */
  risk?: "loosens a check" | "changes GitHub";
  /** The change loosens a check its own run had just failed. */
  failedFirst?: boolean;
};

const NO_REASON = "No reason given.";

/** What starts the report the service writes for a harness proposal an agent filed. */
const HARNESS_REPORT = "Harness proposal";

const waits = (c: { state?: string }) => c.state === undefined || c.state === "proposed";

/** Whether an agent asked for this change, and not the app or you. */
export const askedByAgent = (c: Pick<Change, "asked" | "why">): boolean => !!c.asked || (c.why ?? "").startsWith(HARNESS_REPORT);

/** A folder as a person names it: `03-skills` → Skills. */
const folderName = (path: string) => {
  const first = path.includes("/") ? path.split("/")[0].replace(/^[\d. _-]+/, "").replace(/[-_]/g, " ").trim() : "";
  return first ? first[0].toUpperCase() + first.slice(1) : "";
};

/** What changes, for a request that came with no title. */
export function changeWords(files: readonly string[]): string {
  const folders = [...new Set(files.map(folderName))];
  const where = folders.length === 1 && folders[0] ? ` in ${folders[0]}` : "";
  return `Change ${files.length === 1 ? "1 file" : `${files.length} files`}${where}`;
}

/** The one line in a harness report that says what the agent needed. */
const reportReason = (why: string) => /^What the work required: (.+)$/m.exec(why)?.[1].trim();

function ofChange(c: Change): Ask {
  const report = (c.why ?? "").startsWith(HARNESS_REPORT);
  const loosens = !!c.proposed_with?.parts.some((p) => /where it relaxes the gate$/i.test(p.title));
  const risk = loosens ? "loosens a check" : c.files.some((f) => f.startsWith(".github/")) ? "changes GitHub" : undefined;
  return {
    key: `change:${c.id}`, kind: "change", id: c.id,
    title: c.asked?.title || (report ? changeWords(c.files) : c.title) || changeWords(c.files),
    why: c.asked?.why || (report ? reportReason(c.why) : undefined) || NO_REASON,
    by: c.asked?.by || null, at: Date.parse(c.created) || 0, risk,
    ...(loosens && c.title.startsWith("⚑") ? { failedFirst: true } : {}),
  };
}

const ofSetup = (r: Setup): Ask => ({
  key: `setup:${r.id}`, kind: "setup", id: r.id,
  title: `${r.action === "uninstall" ? "Remove" : "Set up"} ${r.installer.replace(/-/g, " ")}${r.arg ? ` (${r.arg})` : ""}`,
  why: r.why || NO_REASON, by: r.from || null, at: r.created * 1000,
});

const ofRun = (r: Run): Ask => {
  const n = waitingOnYou(r).length;
  return { key: `run:${r.run}`, kind: "run", id: r.run, title: r.task ? r.task[0].toUpperCase() + r.task.slice(1) : "A run with no task given", why: n === 1 ? "One point is yours to decide." : `${n} points are yours to decide.`, by: null, at: Date.parse(r.at) || 0 };
};

/** Everything agents ask that waits, newest first. A list not read yet is left out. */
export function agentAsks(w: { proposals?: Change[]; setup?: Setup[]; runs?: Run[] }): Ask[] {
  return [
    ...(w.proposals ?? []).filter((c) => waits(c) && askedByAgent(c)).map(ofChange),
    ...(w.setup ?? []).filter((r) => r.state === "waiting").map(ofSetup),
    ...(w.runs ?? []).filter((r) => waitingOnYou(r).length > 0).map(ofRun),
  ].sort((a, b) => b.at - a.at || a.key.localeCompare(b.key));
}

/** The changes that wait and that no agent asked for: the app drafted them, or you did. */
export const ownDrafts = <T extends Pick<Change, "asked" | "why" | "state">>(proposals: readonly T[] = []): T[] => proposals.filter((c) => waits(c) && !askedByAgent(c));
