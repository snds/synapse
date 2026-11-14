// The widths of list + detail and the order they give way in (the briefs' 4.0; contract 5.1c C8):
//
//   1. list 432, a rule in the 24 between, detail 648 or more
//   2. the detail gives up width first, down to 480
//   3. then the list, down to 320
//   4. then the sidebar shows as its rail, which hands its width to the content
//   5. then the detail is pushed over the list, as at medium width
//
// Unicron's frame draws this (AppFrameList, AppFrameDetail, its `shrink`); this file is the
// rule in numbers, so a test holds it and a screen can ask what a width gives.
//
// No imports and no React, so `npm test` runs it directly.

export const LIST = 432;
export const LIST_MIN = 320;
export const DETAIL = 648;
export const DETAIL_MIN = 480;
/** The space between the two columns; the rule stands in it. */
export const GAP = 24;
/** The sidebar's width and its rail's (Unicron's knobs). */
export const SIDEBAR = 204;
export const RAIL = 40;

/** The least content that still holds both columns: 320 + 24 + 480. */
export const SPLIT_MIN = LIST_MIN + GAP + DETAIL_MIN;

export type Step = "full" | "detail" | "list" | "rail" | "push";
export type Columns = {
  /** What has given way at this width. */
  step: Step;
  /** The list's width; the whole content when the detail is pushed. */
  list: number;
  /** The detail's width; the whole content when it is pushed. */
  detail: number;
  /** Whether the sidebar stands as its rail because the columns need its room. */
  rail: boolean;
};

/** Both columns in `content` px, or null when they don't fit. */
function split(content: number): Pick<Columns, "step" | "list" | "detail"> | null {
  if (content >= LIST + GAP + DETAIL) return { step: "full", list: LIST, detail: content - LIST - GAP };
  if (content >= LIST + GAP + DETAIL_MIN) return { step: "detail", list: LIST, detail: content - LIST - GAP };
  if (content >= SPLIT_MIN) return { step: "list", list: content - GAP - DETAIL_MIN, detail: DETAIL_MIN };
  return null;
}

/**
 * The columns for a content width (the window less its gutters and the sidebar with its gap).
 * `sidebar` says what stands beside the content now: `full` can still give its width up.
 */
export function columnsFor(content: number, sidebar: "full" | "rail" | "none" = "full"): Columns {
  const fits = split(content);
  if (fits) return { ...fits, rail: sidebar === "rail" };
  if (sidebar === "full") {
    const wider = split(content + SIDEBAR - RAIL);
    if (wider) return { ...wider, step: "rail", rail: true };
    return { step: "push", list: content + SIDEBAR - RAIL, detail: content + SIDEBAR - RAIL, rail: true };
  }
  return { step: "push", list: content, detail: content, rail: sidebar === "rail" };
}
