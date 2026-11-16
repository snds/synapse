// What a list shows while it is read, once it is read, and when the read fails (the briefs' 4.0,
// "Lists"; cross-app decisions 9). One rule for every list in the app:
//
//   loading      Skeleton rows under the real head; never the agent motion.
//   empty        EmptyState, overline `{NAME} // 000`, a title, one line, at most one action.
//   failed-kept  the read failed but an older answer is held: keep that list, with a critical
//                Banner and "Try again" above it.
//   failed       the read failed and there is nothing to show: EmptyState tone critical, "Try again".
//   list         the list.
//
// No React and no @unicron/ui, so `npm test` runs it directly.

export type ListState = "loading" | "empty" | "failed" | "failed-kept" | "list";

export type ReadLike = {
  /** True until the first answer or the first failure. */
  pending: boolean;
  /** The last read failed. */
  failed: boolean;
  /** An answer is held, from this read or one before it. */
  held: boolean;
  /** The held answer has nothing to list (for this view, chip and filter). */
  empty: boolean;
};

export function listState(r: ReadLike): ListState {
  if (r.failed) return r.held ? "failed-kept" : "failed";
  if (r.pending && !r.held) return "loading";
  if (!r.held) return "loading";
  return r.empty ? "empty" : "list";
}

/** An empty list's overline (decisions 9): the place's name and `00`. The overline role sets the capitals. */
export const emptyOverline = (name: string): string => `${name} // 000`;

/** A list that couldn't be read and has nothing to show: its overline says so (the briefs' 5.4, Y-35). */
export const failedOverline = (name: string): string => `${name} // Not read`;

/** What a failed read says, in the service's own words. */
export const errorWords = (error: unknown): string => (error instanceof Error ? error.message : error == null ? "" : String(error));

/** How many Skeleton rows stand in for a list that is being read: as many as fit, five at most (States / 04). */
export const SKELETON_ROWS = 5;
