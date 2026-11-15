// The shell's side of first run (Y-35): once the facts are read, it opens `/welcome` one time.
import { useEffect, useRef } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate, useRouterState } from "@tanstack/react-router";
import { agentEntriesQuery } from "@/components/AgentAppsView";
import { usePrefs } from "@/components/settings/store";
import { overviewQuery } from "@/lib/engine";
import { resolve } from "@/lib/prefs";
import { agentAppsQuery } from "@/shared/queries";
import { ONBOARDING_KEY, shouldShowFirstRun } from "./first-run";

export function useFirstRun(): void {
  const overview = useQuery(overviewQuery);
  const { entries, ctx, ready } = usePrefs();
  const apps = useQuery(agentAppsQuery);
  const placed = useQuery(agentEntriesQuery);
  const path = useRouterState({ select: (s) => s.location.pathname });
  const navigate = useNavigate();
  const opened = useRef(false);
  const due = shouldShowFirstRun({
    read: !!overview.data,
    answered: ready ? resolve<string | null>(entries, ONBOARDING_KEY, ctx, null).value !== null : undefined,
    found: apps.data?.filter((a) => a.detected).length,
    placed: placed.data?.files.length,
  });
  useEffect(() => {
    if (!due || opened.current || path === "/welcome") return;
    opened.current = true;
    void navigate({ to: "/welcome" });
  }, [due, path, navigate]);
}
