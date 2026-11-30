// The router's side of the places (nav.ts holds the plain rules): where you are, and going
// somewhere from code that isn't a link.
import { useCallback } from "react";
import { useNavigate, useRouterState } from "@tanstack/react-router";
import { currentItem, placeOf, type Place } from "./nav";

/** The place the address shows: "/" is the Overview, "/health" is Checks, "/<place>" the rest. */
export function usePlace(): Place {
  return placeOf(useRouterState({ select: (s) => s.location.pathname }));
}

/** The navigation item that is current now, or null on a place that has none (nav.ts, `currentItem`). */
export function useCurrentItem(): string | null {
  return useRouterState({ select: (s) => currentItem(s.location.pathname, s.location.search as { app?: unknown; tab?: unknown }) });
}

/** Goes to a place, for code that isn't a link (the command menu, a key). */
export function useGoTo() {
  const navigate = useNavigate();
  return useCallback(
    (p: Place) =>
      p === "home" ? navigate({ to: "/" })
      : p === "health" ? navigate({ to: "/health" })
      : p === "projects" ? navigate({ to: "/projects" })
      : p === "library" ? navigate({ to: "/library" })
      : p === "graph" ? navigate({ to: "/graph" })
      : p === "skills" ? navigate({ to: "/skills" })
      : p === "harnesses" ? navigate({ to: "/harnesses" })
      : p === "history" ? navigate({ to: "/history" })
      : p === "settings" ? navigate({ to: "/settings" })
      : p === "personas" ? navigate({ to: "/personas" })
      : p === "agents" ? navigate({ to: "/agents" })
      : p === "search" ? navigate({ to: "/search" })
      : p === "import" ? navigate({ to: "/import" })
      : p === "merge" ? navigate({ to: "/merge" })
      : p === "create" ? navigate({ to: "/start" })
      : navigate({ to: "/$place", params: { place: p } }),
    [navigate],
  );
}
