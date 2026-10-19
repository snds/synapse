// Import into this workspace (Stage 3 item 11, D99): the service's merge plan, in the shape it
// sends, grouped the way the screen shows it. No imports here, so `npm test` runs it directly.

export type MergeAction = "add" | "skip-identical" | "keep-yours" | "union" | "replace" | "keep-both" | "leave" | "held";

export type MergeItem = {
  from: string;
  to: string | null;
  node_type: string | null;
  action: MergeAction;
  choices: MergeAction[];
  reason: string;
  inbox: boolean;
  beside?: string;
};

export type MergePlan = { source: string; source_dialect: string; target: string; slug: string; items: MergeItem[]; counts: Record<string, number> };

export const ACTION_LABEL: Record<MergeAction, string> = {
  add: "Bring it in",
  "skip-identical": "Already here",
  "keep-yours": "Keep yours",
  union: "Keep yours, add their list values",
  replace: "Replace yours with theirs",
  "keep-both": "Keep both, theirs beside yours",
  leave: "Leave it out",
  held: "Held back",
};

export type Groups = { clashes: MergeItem[]; inbox: MergeItem[]; adds: MergeItem[]; identical: MergeItem[]; held: MergeItem[]; leave: MergeItem[] };

/** The plan's items in the screen's groups: what needs a look first, then the rest. */
export function groups(items: MergeItem[]): Groups {
  const g: Groups = { clashes: [], inbox: [], adds: [], identical: [], held: [], leave: [] };
  for (const i of items) {
    if (i.inbox) g.inbox.push(i);
    else if (i.action === "union" || i.action === "keep-yours") g.clashes.push(i);
    else if (i.action === "add") g.adds.push(i);
    else if (i.action === "skip-identical") g.identical.push(i);
    else if (i.action === "held") g.held.push(i);
    else g.leave.push(i);
  }
  return g;
}

/** What the merge will write with your choices: files added or replaced, kept beside, or yours edited. */
export function writes(items: MergeItem[], choices: Record<string, MergeAction>): number {
  return items.filter((i) => {
    const a = choices[i.from] ?? i.action;
    return a === "add" || a === "replace" || a === "keep-both" || a === "union";
  }).length;
}

/** The reasons things stay with the source, each with how many. */
export function leaveReasons(items: MergeItem[]): [string, number][] {
  const m = new Map<string, number>();
  for (const i of items) m.set(i.reason, (m.get(i.reason) ?? 0) + 1);
  return [...m.entries()].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
}
