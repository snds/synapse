// The first skills, drafted from what the person says about their work (X16 fixes). Once they
// stop typing, one short run on a small model (the service's `skills_draft`, through the agent
// bridge) drafts a few skills, shown on the same step. With no agent app connected, or a run that
// fails or gives nothing usable, there are simply no drafted skills and the step works as before.
import { useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import type { BridgeAccount } from "@/generated/BridgeAccount";
import type { BridgeRun } from "@/generated/BridgeRun";
import { chatAccount } from "@/lib/chat";
import { api } from "@/lib/engine";

export type About = { role: string; summary: string; interests: string };
export type DraftedSkill = { name: string; kind: "hub"; level: "intermediate"; desc: string; triggers: string };

/** How long after the last keystroke the draft starts. */
const SETTLE_MS = 1500;
/** The longest the screen waits for a draft. */
const LIMIT_MS = 120_000;

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

/** The value once it has stopped changing for `ms`. */
function useSettled<T>(value: T, ms: number): T {
  const [settled, setSettled] = useState(value);
  useEffect(() => {
    const t = setTimeout(() => setSettled(value), ms);
    return () => clearTimeout(t);
  }, [value, ms]);
  return settled;
}

const empty = (a: About) => !a.role.trim() && !a.summary.trim() && !a.interests.trim();

/** One draft from `about`, on the first agent app that runs; none when there is no such app. */
export async function draftSkills(account: string, about: About): Promise<DraftedSkill[]> {
  try {
    const started = await api<{ run: BridgeRun }>("skills_draft", { id: account, about });
    const until = Date.now() + LIMIT_MS;
    for (let run = started.run; run.state === "running"; run = await api<BridgeRun>("bridge_run", { id: run.id })) {
      if (Date.now() > until) return [];
      await wait(800);
    }
    return (await api<{ skills: DraftedSkill[] }>("skills_drafted", { run: started.run.id })).skills;
  } catch {
    return [];
  }
}

/** The drafted skills for what the person has said so far, and whether a draft is running. */
export function useSkillDraft(about: About) {
  const accounts = useQuery({ queryKey: ["bridge_agents"], queryFn: () => api<{ accounts: BridgeAccount[] }>("bridge_agents"), staleTime: 30_000 });
  const account = chatAccount(accounts.data?.accounts ?? []);
  const settled = useSettled(about, SETTLE_MS);
  const draft = useQuery({
    queryKey: ["skills_draft", account?.id, settled.role.trim(), settled.summary.trim(), settled.interests.trim()],
    queryFn: () => draftSkills(account!.id, settled),
    enabled: !!account && !empty(settled),
    staleTime: Infinity,
    retry: false,
  });
  return { skills: draft.data, drafting: draft.isFetching, agent: !!account };
}
