// A row's actions, declared once (the briefs' 4.0 "Row actions without a gesture", Y-02's row
// swipes; contract 6.4; cross-app decisions 10). One declaration gives:
//
//   - the right swipe: the single leading action (Open, as a rule);
//   - the left swipe: the trailing actions, drawn from the content outwards, the outermost primary;
//   - the overflow button on the row (on hover and focus with a mouse, always on touch), the Menu
//     key and Shift+F10, and a right click: every action above, then the menu's own items.
//
// Two flags keep a gesture safe:
//
//   reversible  the action can be taken back (it opens something, or writes only a proposal to
//               review). Only then does a full swipe run it. Any other action is revealed by the
//               swipe and waits for a tap on purpose.
//   confirm     the action is an approval or spends something: nothing in the row runs it. Every way
//               in (a full swipe, a tap on its tile, its menu item) calls `review`, which opens the
//               place where the person decides. It never has a `run`.
//
// No React and no @unicron/ui, so `npm test` runs it directly. The mapping onto Unicron's SwipeRow
// is `swipeActions`; `fullSwipe` says what a full swipe does with an action, by the same rule.

/** A Carbon icon's name. Typed loosely here so this file needs no @unicron/ui; the row checks it. */
export type IconId = string;

type Base = {
  /** The tile's word and the menu item's, in sentence case ("Draft"). The tile sets the capitals. */
  label: string;
  /**
   * The fuller words where the tile's are short ("Fix with Claude Code" for "Fix"): every menu shows
   * them, and they are the tile's name for a screen reader (Unicron's `menuLabel`; Synapse 21).
   */
  long?: string;
  icon: IconId;
  /** Default: primary for the outermost trailing action and the leading one, neutral for the rest. */
  tone?: "primary" | "neutral" | "needs-you";
  /** Shown, dimmed, and never run. */
  disabled?: boolean;
};

/** An action the row runs: a tap, its menu item, and (only when `reversible`) a full swipe. */
export type RunAction = Base & { run: () => void; reversible?: boolean; confirm?: false };

/** An approval, or anything that spends: the row only ever opens its review. */
export type ConfirmAction = Base & { confirm: true; review: () => void };

export type RowAction = RunAction | ConfirmAction;

/** A menu-only item (Copy link, Open file): in the overflow menu, never on a swipe. */
export type MenuItem = { label: string; icon?: IconId; run: () => void; disabled?: boolean };

export type RowActions = {
  /** What a right swipe reaches. */
  leading?: RowAction;
  /** What a left swipe reveals, from the content outwards; the last is the outermost. */
  trailing?: readonly RowAction[];
  /** More, in the overflow menu only, after the swipe actions. */
  menu?: readonly MenuItem[];
};

/** Unicron's SwipeRow action, as its props take it (swipe-row.d.ts), with the icon left loose. */
export type SwipeAction =
  | (Base & { confirm?: false; onAction: () => void; reversible?: boolean })
  | (Base & { confirm: true; onReview: () => void });

/** One declared action as SwipeRow takes it. A confirm action carries no `onAction` at all. */
export function toSwipe(a: RowAction): SwipeAction {
  const base = { label: a.label, menuLabel: a.long, icon: a.icon, tone: a.tone, disabled: a.disabled };
  if (a.confirm) return { ...base, confirm: true, onReview: a.review };
  return { ...base, onAction: a.run, reversible: a.reversible === true };
}

/** The declaration as SwipeRow's `leading` and `trailing`. */
export function swipeActions(d: RowActions): { leading?: SwipeAction; trailing: SwipeAction[] } {
  return { leading: d.leading ? toSwipe(d.leading) : undefined, trailing: (d.trailing ?? []).map(toSwipe) };
}

/**
 * What a full swipe does with the action it reaches (contract 6.4, mirrored from Unicron's
 * SwipeRow): a reversible action runs; a confirm action opens its review; any other action does
 * nothing beyond opening the row; a disabled one does nothing.
 */
export function fullSwipe(a: SwipeAction | undefined): "run" | "review" | "open-only" {
  if (!a || a.disabled) return "open-only";
  if (a.confirm) return "review";
  return a.reversible ? "run" : "open-only";
}

/** Every action of the row in the order its menu lists them: leading, then trailing from the inside out, then the menu's own. */
export function menuOrder(d: RowActions): { label: string; icon?: IconId; disabled?: boolean; activate: () => void }[] {
  const swipe = [...(d.leading ? [d.leading] : []), ...(d.trailing ?? [])].map((a) => ({
    label: a.long ?? a.label,
    icon: a.icon,
    disabled: a.disabled,
    // From the menu, a confirm action opens its review too: nothing in the row approves or spends.
    activate: () => {
      if (a.disabled) return;
      if (a.confirm) a.review();
      else a.run();
    },
  }));
  const own = (d.menu ?? []).map((m) => ({ label: m.label, icon: m.icon, disabled: m.disabled, activate: () => !m.disabled && m.run() }));
  return [...swipe, ...own];
}

/** Whether the declaration gives the row anything to swipe or a menu to open. */
export const hasActions = (d: RowActions): boolean => !!d.leading || (d.trailing?.length ?? 0) > 0 || (d.menu?.length ?? 0) > 0;
