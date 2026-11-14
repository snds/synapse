// Opening and closing a peek (the briefs' Y-03, rule 4). A peek lives in the address as
// `peek=<kind>:<id>` over whatever place is on show, so a link lands on it and closing clears it.
import { useCallback } from "react";
import { useNavigate } from "@tanstack/react-router";
import { withPeek, type Params } from "@/shared/list-detail/selection";

/** What had focus when the peek opened: it gets focus back when the peek closes. */
let opener: HTMLElement | null = null;
export const takeOpener = (): HTMLElement | null => {
  const el = opener;
  opener = null;
  return el;
};

/** Opens `kind:id` as a peek over the place on show. Everything under it stays as it is. */
export function useOpenPeek(): (kind: string, id: string) => void {
  const navigate = useNavigate();
  return useCallback(
    (kind, id) => {
      // A peek opened from inside a peek keeps the first opener: that is where focus returns.
      if (!opener && document.activeElement instanceof HTMLElement) opener = document.activeElement;
      void navigate({ to: "." as never, search: ((prev: Params) => withPeek(prev, { kind, id })) as never });
    },
    [navigate],
  );
}

/** Closes the peek on show and clears it from the address. */
export function useClosePeek(): () => void {
  const navigate = useNavigate();
  return useCallback(() => void navigate({ to: "." as never, search: ((prev: Params) => withPeek(prev, null)) as never, replace: true }), [navigate]);
}
