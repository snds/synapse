// Settings › Connections › Agent sign-ins (D274): every agent app that connects through its own
// sign-in, whether it is on this computer, who it is signed in as, and Connect or Disconnect.
// Connect opens the four-step dialog (SY-96 to SY-99, SY-105). The order is the writer order:
// the first connected app writes suggestions when the local writing model isn't in use.
import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Button, ListRow, Skeleton, toast } from "@unicron/ui";
import { ConnectAgentDialog } from "@/components/ConnectAgentDialog";
import { Group, SettingsPage } from "@/components/settings/Controls";
import type { BridgeAccount } from "@/generated/BridgeAccount";
import type { BridgeKind } from "@/generated/BridgeKind";
import type { SigninFacts } from "@/generated/SigninFacts";
import { api } from "@/lib/engine";
import { signinRowMeta } from "@/lib/signin";

export type SigninApp = { facts: SigninFacts; found: string | null; accounts: BridgeAccount[] };

export const signinAppsQuery = { queryKey: ["bridge_signin_apps"], queryFn: () => api<SigninApp[]>("bridge_signin_apps"), staleTime: 30_000 };

export function SigninsSection() {
  const queries = useQueryClient();
  const apps = useQuery(signinAppsQuery);
  const [connecting, setConnecting] = useState<BridgeKind | null>(null);
  const disconnect = useMutation({
    mutationFn: (id: string) => api<boolean>("bridge_disconnect", { id }),
    onSuccess: (_, id) => {
      void queries.invalidateQueries({ queryKey: ["bridge_signin_apps"] });
      void queries.invalidateQueries({ queryKey: ["bridge_agents"] });
      toast(`Disconnected ${id}. Its own sign-in is left as it was.`);
    },
    onError: (e) => toast.error(`Not disconnected: ${String(e)}`),
  });
  return (
    <SettingsPage
      title="Agent sign-ins"
      description="Agent apps that write suggestions with their own model, each through your own sign-in. Synapse never holds the password or token: each app keeps its own sign-in."
    >
      <Group title="Apps">
        {apps.isPending ? (
          <Skeleton variant="row" />
        ) : apps.isError ? (
          <p role="alert" className="type-caption text-critical-text">Couldn't read the apps: {String(apps.error)}</p>
        ) : (
          <ul aria-label="Agent apps that sign in" className="flex flex-col">
            {apps.data.map((a) => {
              const mine = a.accounts[0];
              return (
                <ListRow
                  key={a.facts.kind}
                  render={<li />}
                  title={a.facts.label}
                  meta={signinRowMeta(a)}
                  metaStyle="label"
                  action={mine ? (
                    <Button variant="secondary" loading={disconnect.isPending && disconnect.variables === mine.id} onClick={() => disconnect.mutate(mine.id)}>Disconnect</Button>
                  ) : (
                    <Button variant="secondary" onClick={() => setConnecting(a.facts.kind)}>{a.found ? "Connect" : "Install"}</Button>
                  )}
                />
              );
            })}
          </ul>
        )}
      </Group>
      {connecting && (
        <ConnectAgentDialog kind={connecting} open onOpenChange={(o) => !o && setConnecting(null)} />
      )}
    </SettingsPage>
  );
}
