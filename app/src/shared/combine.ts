// Combine an overlap (L2.8, SY-24) without a chat (tray design G9: Synapse keeps no chats). The
// agent drafts the combined item through the bridge; when its run ends, the service checks the
// draft and saves it as one proposal. Nothing is written until the person reviews it, so the run
// goes on quietly and a toast says when the draft is ready, with Review to open it.
import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { toast } from "@unicron/ui";
import { chatAccount, replyOf } from "@/lib/chat";
import type { CombineResult, CombineTarget, OverlapRecord } from "@/lib/combine";
import { api, proposalsQuery } from "@/lib/engine";
import { useOpenPeek } from "@/shared/peek/open";
import type { BridgeAccount } from "@/generated/BridgeAccount";
import type { BridgeRun } from "@/generated/BridgeRun";

/** How often a draft's run is asked about while it goes on. */
const FOLLOW_MS = 800;

const wait = (ms: number) => new Promise((done) => setTimeout(done, ms));
const words = (e: unknown) => (e instanceof Error ? e.message : String(e));

/** Starts a combine's draft; `busy` is the overlap being drafted, if any. */
export function useCombine(): { combine: (overlap: OverlapRecord) => void; busy: string | null } {
  const queries = useQueryClient();
  const openPeek = useOpenPeek();
  const [busy, setBusy] = useState<string | null>(null);

  const combine = (overlap: OverlapRecord) => {
    if (busy) return;
    setBusy(overlap.id);
    void (async () => {
      try {
        const { accounts } = await queries.fetchQuery({
          queryKey: ["bridge_agents"],
          queryFn: () => api<{ accounts: BridgeAccount[] }>("bridge_agents"),
          staleTime: 30_000,
        });
        const account = chatAccount(accounts);
        if (!account) throw new Error("No agent can draft it yet. Set one up in Agents.");
        let { run } = await api<{ run: BridgeRun; target: CombineTarget }>("overlap_combine_start", { id: account.id, overlap, prompt: "" });
        toast("Drafting the combined item. It's saved for review when it's ready.");
        while (run.state === "running") {
          await wait(FOLLOW_MS);
          run = await api<BridgeRun>("bridge_run", { id: run.id });
        }
        if (run.state !== "done") throw new Error(replyOf(run).error ?? "The draft stopped before it was done.");
        const r = await api<CombineResult>("overlap_combine_finish", { run: run.id });
        void queries.invalidateQueries({ queryKey: proposalsQuery.queryKey });
        toast.success(`Saved for review: ${r.proposal.title}`, { action: { label: "Review", onClick: () => openPeek("proposal", r.proposal.id) } });
      } catch (e) {
        toast.error(words(e));
      } finally {
        setBusy(null);
      }
    })();
  };

  return { combine, busy };
}
