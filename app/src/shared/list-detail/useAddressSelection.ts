// The selected item of a list, kept in the address (D107; the briefs' Y-03), so a reload or a
// link lands on the same row. Beside the detail a new selection replaces the address (Back leaves
// the place, as it always has); where the detail is a pushed screen it is a step of its own, so
// Back returns to the list.
import { useCallback } from "react";
import { useNavigate, useRouterState } from "@tanstack/react-router";
import { useAppFrame } from "@unicron/ui";
import { flag, str } from "@/shared/search-params";
import { withFocus, withSelection, type Params } from "./selection";

/** Set by a press that selects, read once by the detail: it takes focus only when a person opened it. */
let pressed = false;
export const takePress = (): boolean => {
  const was = pressed;
  pressed = false;
  return was;
};

export type Select = (id: string | undefined, how?: { quiet?: boolean }) => void;

/**
 * Reads and writes the selection `key` names (`issue`, `fix`, `skill`). `drops` are parameters
 * that belong to one selection and go when it changes. `quiet` selects without moving focus (the
 * row a list chose by itself).
 */
export function useAddressSelection(key: string, drops: readonly string[] = []): [string | undefined, Select] {
  const selected = useRouterState({ select: (s) => str((s.location.search as Params)[key]) });
  const navigate = useNavigate();
  const { split } = useAppFrame();
  const select = useCallback<Select>(
    (id, how) => {
      pressed = !how?.quiet && id !== undefined;
      void navigate({
        to: "." as never,
        search: ((prev: Params) => withSelection(prev, key, id, drops)) as never,
        // A pushed detail is a screen: opening it is a step Back undoes. Closing one never adds a step.
        replace: split || id === undefined || !!how?.quiet,
      });
    },
    // `drops` is a literal at every call site; its values are what matter.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [navigate, key, split, drops.join(" ")],
  );
  return [selected, select];
}

/** Focus (Y-03, rule 5): the list hidden so the detail has the room, kept in the address as `focus=1`. */
export function useAddressFocus(): [boolean, (on: boolean) => void] {
  const on = useRouterState({ select: (s) => !!flag((s.location.search as Params).focus) });
  const navigate = useNavigate();
  const set = useCallback(
    (next: boolean) => void navigate({ to: "." as never, search: ((prev: Params) => withFocus(prev, next)) as never, replace: true }),
    [navigate],
  );
  return [on, set];
}
