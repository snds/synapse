// Open the thing in place (Sean's feedback, 2026-10-28, f-open-in-place): an action that would go
// to another page only to show a sheet there opens it where you are. Since 2026-11 that is the
// peek (shared/peek; the briefs' Y-03, rule 4): a non-modal layer over the right of the content,
// kept in the address, with "Open in {section}" as the way to the item's own page.
//
// This file keeps the names the screens already call. `useOpenInPlace` is an alias: a fix opens
// the `fix` peek, an issue the `check` peek, and the issues that need your decision are a group
// of Checks, so that one goes there.
import { useCallback } from "react";
import { useNavigate, useRouterState } from "@tanstack/react-router";
import { PeekOpenContext } from "@/shared/peek/context";
import { useOpenPeek } from "@/shared/peek/open";
import { parsePeek } from "@/shared/search-params";

export type InPlaceTarget = { kind: "fix"; id: string } | { kind: "issue"; id: string; fromDecisions?: boolean } | { kind: "decisions" };

/** Opens a thing in place: as a peek over the page you're on. */
export function useOpenInPlace(): (t: InPlaceTarget) => void {
  const peek = useOpenPeek();
  const navigate = useNavigate();
  // An item of the section you are in opens in its detail column, not as a peek (Y-03, rule 3).
  const onChecks = useRouterState({ select: (s) => s.location.pathname }) === "/health";
  return useCallback(
    (t: InPlaceTarget) => {
      if (t.kind === "decisions") return void navigate({ to: "/health", search: { remedy: "decision" } });
      if (t.kind === "fix") return onChecks ? void navigate({ to: "/health", search: { tab: "fixes", fix: t.id } }) : peek("fix", t.id);
      return onChecks ? void navigate({ to: "/health", search: { issue: t.id } }) : peek("check", t.id);
    },
    [peek, navigate, onChecks],
  );
}

/** A sheet opened in place used to link to its source; a peek's head has "Open in {section}" instead. */
export const useInPlaceSource = (): null => null;

/** Tells the page whether a peek lies over it. The peek itself is drawn by the shell (`PeekHost`). */
export function InPlaceProvider({ children }: { children: React.ReactNode }) {
  const open = useRouterState({ select: (s) => !!parsePeek((s.location.search as Record<string, unknown>).peek) });
  return <PeekOpenContext.Provider value={open}>{children}</PeekOpenContext.Provider>;
}
