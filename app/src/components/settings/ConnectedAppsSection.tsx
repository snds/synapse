import { useQuery } from "@tanstack/react-query";
import brand from "@brand/brand.json";
import { useNavigate } from "@tanstack/react-router";
import { Badge, Button } from "@unicron/ui";
import { Group, Row, SettingsPage } from "@/components/settings/Controls";
import { api } from "@/lib/engine";
import { warpcoreWords, type ConnectedApps } from "@/lib/connected-apps";

/**
 * Settings › Connected apps (tray design G4, approved 2026-11-28): Warpcore, found on this
 * computer with no config, or reached from another one through the remote listener. Each app
 * works alone; this only says whether the two are together. Agent apps live in their own place.
 */
export function ConnectedAppsSection() {
  const navigate = useNavigate();
  const q = useQuery({ queryKey: ["connected_apps"], queryFn: () => api<ConnectedApps>("connected_apps"), staleTime: 60_000 });
  const w = warpcoreWords(q.data?.warpcore, brand.name);
  return (
    <SettingsPage title="Connected apps">
      <Group title="Apps">
        <Row label="Warpcore" description={w.detail} control={w.connected ? <Badge variant="outline">Connected</Badge> : undefined} />
      </Group>
      <Group title="Agent apps">
        <Row label="Claude Code, Codex, Cursor and more" description={`Which ones have ${brand.name}'s tools, and their sign-ins.`} control={<Button variant="secondary" onClick={() => void navigate({ to: "/agents" })}>Open Agents</Button>} />
      </Group>
    </SettingsPage>
  );
}
