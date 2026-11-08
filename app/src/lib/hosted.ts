// The hosted surfaces checklist (Stage 4 item 13, D200): vendor connectors and cloud environments,
// which sign in on the vendor's servers, out of the gateway's reach. The service builds the list;
// this orders it and puts each item's state in words.

export type HostedRepo = {
  repo: string;
  persona: string;
  identity: string | null;
  account: string | null;
  needs: string;
  reached: boolean | null;
};
export type HostedItem = {
  key: string;
  title: string;
  look: string;
  state: "ok" | "due" | "problem";
  checked: string | null;
  due: string;
  problems: string[];
  repos: HostedRepo[];
};
export type Hosted = { items: HostedItem[]; file: string; environments: number; today: string };

const ORDER: Record<HostedItem["state"], number> = { problem: 0, due: 1, ok: 2 };

/** Problems first, then what's due, then what's done; within each, the soonest reminder first. */
export function ordered(items: HostedItem[]): HostedItem[] {
  return [...items].sort((a, b) => ORDER[a.state] - ORDER[b.state] || a.due.localeCompare(b.due) || a.key.localeCompare(b.key));
}

/** One item's state, in a few words. */
export function stateWords(i: HostedItem): string {
  if (i.state === "problem") return "Needs a fix";
  if (i.state === "due") return i.checked ? `Due: last checked ${i.checked}` : "Due: never checked";
  return `Checked ${i.checked}, next by ${i.due}`;
}

/** The checklist's one-line summary. */
export function summary(items: HostedItem[]): string {
  const problems = items.filter((i) => i.state === "problem").length;
  const due = items.filter((i) => i.state === "due").length;
  if (items.length === 0) return "Nothing to check: the gateway routes no services yet, and no cloud environments are listed.";
  if (problems + due === 0) return `All ${items.length} checked. Each comes due again on its reminder date.`;
  const parts = [problems && `${problems} ${problems === 1 ? "needs" : "need"} a fix`, due && `${due} due`].filter(Boolean);
  return `${parts.join(", ")}, of ${items.length}.`;
}

/** Whether the repos of one environment belong to more than one persona (allowed, D145). */
export const mixed = (i: HostedItem) => new Set(i.repos.map((r) => r.persona)).size > 1;
