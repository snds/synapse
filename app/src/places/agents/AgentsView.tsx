import { useNavigate, useSearch } from "@tanstack/react-router";
import { AgentAppsSection } from "@/components/AgentAppsView";
import { Page } from "@/components/Page";

/**
 * Agents: the agent apps found on this device, what each reads from the workspace, and how to
 * connect the ones that aren't yet. A section of Settings until 2026-11 (F4); a place of its own
 * now, with the app that's open in the address.
 */
export function AgentsView() {
  const { app } = useSearch({ from: "/agents" });
  const navigate = useNavigate({ from: "/agents" });
  return (
    <Page place="agents">
      <div className="mx-auto flex w-full max-w-4xl flex-col gap-7 p-6 pb-16">
        <p className="max-w-prose text-sm text-muted-foreground">
          The agent apps found on this device, what each reads from the workspace, and how to connect the ones that aren't yet.
        </p>
        <AgentAppsSection app={app} onApp={(id) => void navigate({ search: (prev) => ({ ...prev, app: id }), replace: true })} />
      </div>
    </Page>
  );
}
