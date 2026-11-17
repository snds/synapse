// Starting a gathering (Stage L item L1.7): from the draft page's form, its "Make it a skill",
// and the chat when the words say "gather what I already know about …". The service searches,
// drafts and starts the agent; the draft page follows it.
import { useCallback, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { api } from "@/lib/engine";
import { chatAccount } from "@/lib/chat";
import type { GatherKind } from "@/lib/gather";
import type { BridgeAccount } from "@/generated/BridgeAccount";
import type { Gathering } from "@/generated/Gathering";

/** The connected agent accounts: the same query the chat reads. */
export const accountsQuery = {
  queryKey: ["bridge_agents"],
  queryFn: () => api<{ accounts: BridgeAccount[] }>("bridge_agents"),
  staleTime: 30_000,
};

/** Starts a gathering with the chat's account and opens its draft page. */
export function useStartGathering() {
  const accounts = useQuery(accountsQuery);
  const account = chatAccount(accounts.data?.accounts ?? []);
  const navigate = useNavigate();
  const [starting, setStarting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const start = useCallback(
    async (topic: string, kind: GatherKind) => {
      if (!account) return;
      setStarting(true);
      setError(null);
      try {
        const g = await api<Gathering>("gather_start", { id: account.id, topic, kind });
        void navigate({ to: "/draft", search: { id: g.id } });
      } catch (e) {
        setError(e instanceof Error ? e.message : String(e));
      } finally {
        setStarting(false);
      }
    },
    [account, navigate],
  );
  return { start, starting, error, account, noAgent: accounts.isSuccess && !account };
}
