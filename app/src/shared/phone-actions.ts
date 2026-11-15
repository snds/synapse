// A pushed screen's own actions on a phone (the briefs' 4.0, "Phone"; contract 5.1b #2 and #3).
// A screen says them once, here, and the shell's phone chrome draws them where the frames put
// them: up to two neutral float buttons at the end of the top bar (edit, more), one neutral float
// button at the start of the bottom row, and the screen's primary at its end. On a desktop the
// chrome isn't drawn, so a screen keeps its ordinary buttons there and calls this as well.
//
// Rules for what is passed (the chrome can't check them):
// - `top`: at most two `FloatButton size="l"`, neutral.
// - `start`: one `FloatButton size="l"`, neutral.
// - `end`: one `FloatButton size="l" kind="primary"`. A button that approves, allows or spends
//   is `extended`, so it shows its word (cross-app decisions 10), even where a frame draws an icon.
// - Nothing that approves runs from a swipe or a long press.
import { useEffect, useId, useSyncExternalStore, type ReactNode } from "react";

export type PhoneActions = {
  /** The top bar's end: up to two neutral float buttons. */
  top?: ReactNode;
  /** The bottom row's start: one neutral float button. */
  start?: ReactNode;
  /** The bottom row's end: the screen's one primary float button. */
  end?: ReactNode;
};

// One screen shows at a time, so one set of actions is current: the last screen that said any.
// The chrome is a sibling of the screens, not their parent, so a screen that renders again hands
// its new nodes over here without the chrome's update ever rendering the screen again.
let owner: string | null = null;
let current: PhoneActions | null = null;
const listeners = new Set<() => void>();
const tell = () => listeners.forEach((l) => l());
const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => void listeners.delete(l);
};

/**
 * Says this screen's actions for the phone's chrome. Call it once in the screen, with the buttons
 * as they are now; they follow each render, and go when the screen leaves. A screen with none
 * doesn't call it, and its bottom row is then left out.
 */
export function usePhoneActions(actions: PhoneActions): void {
  const id = useId();
  const { top, start, end } = actions;
  // Every render: the nodes are new each time, and the chrome draws the latest.
  useEffect(() => {
    owner = id;
    current = { top, start, end };
    tell();
  });
  useEffect(
    () => () => {
      if (owner !== id) return;
      owner = null;
      current = null;
      tell();
    },
    [id],
  );
}

/** The actions of the screen on show, for the chrome. Null when the screen has none. */
export function useShownPhoneActions(): PhoneActions | null {
  return useSyncExternalStore(subscribe, () => current, () => null);
}
