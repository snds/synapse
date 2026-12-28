// How the setup's copied skills fit the person (SEA-155, D291). Once the preview's catalog items
// are read, one short run on a small model (the service's `skills_fit`, through the agent bridge)
// says which skills should work differently for them. Each fit shows in the preview as its own
// file, which they can leave out. With no agent app connected, or a run that fails or gives
// nothing usable, there are simply no fits and every skill is written as it came.
import { useQuery } from "@tanstack/react-query";
import type { BridgeAccount } from "@/generated/BridgeAccount";
import type { BridgeRun } from "@/generated/BridgeRun";
import type { ItemKey } from "@/generated/ItemKey";
import type { SkillFit } from "@/generated/SkillFit";
import { chatAccount } from "@/lib/chat";
import type { Spec } from "@/lib/create";
import { api } from "@/lib/engine";
import { followRun } from "@/lib/run";

/** The fits for `keep`'s skills, on the agent account; none when there is nothing to fit. */
async function fitSkills(account: string, spec: Spec, keep: ItemKey[]): Promise<SkillFit[]> {
  try {
    const { run } = await api<{ run: BridgeRun | null }>("skills_fit", { id: account, spec, keep });
    if (!run || !(await followRun(run))) return [];
    return (await api<{ fits: SkillFit[] }>("skills_fitted", { run: run.id })).fits;
  } catch {
    return [];
  }
}

/** The fits for this setup, asked for once it is `ready`, and whether they are being made. */
export function useSkillFits(spec: Spec | undefined, items: ItemKey[], ready: boolean) {
  const accounts = useQuery({ queryKey: ["bridge_agents"], queryFn: () => api<{ accounts: BridgeAccount[] }>("bridge_agents"), staleTime: 30_000 });
  const account = chatAccount(accounts.data?.accounts ?? []);
  const fits = useQuery({
    queryKey: ["skills_fit", account?.id, JSON.stringify(spec), items],
    queryFn: () => fitSkills(account!.id, spec!, items),
    enabled: ready && !!account && !!spec && items.length > 0,
    staleTime: Infinity,
    retry: false,
  });
  return { fits: fits.data, fitting: fits.isFetching };
}
