// "Draft in Warpcore" (D298): asks for the same draft in a new Warpcore chat, where the request
// waits to be sent. Only shown with Warpcore's address known, so Synapse works the same without it.
import { useQuery } from "@tanstack/react-query";
import brand from "@brand/brand.json";
import { Button, Icon, toast } from "@unicron/ui";
import { warpcoreDraftUrl, type DraftAsk } from "@/lib/ask";
import type { ConnectedApps } from "@/lib/connected-apps";
import { api, openUrl } from "@/lib/engine";

/** Warpcore's address on this computer, or null when there is none. */
export function useWarpcoreUrl(): string | null {
  const apps = useQuery({ queryKey: ["connected_apps"], queryFn: () => api<ConnectedApps>("connected_apps"), staleTime: 60_000 });
  return apps.data?.warpcore.url ?? null;
}

export function DraftInWarpcore(ask: DraftAsk) {
  const url = useWarpcoreUrl();
  if (!url) return null;
  return (
    <Button
      type="button"
      variant="secondary"
      disabled={!ask.about.trim()}
      onClick={() => void openUrl(warpcoreDraftUrl(url, ask, brand.name)).catch((e) => toast.error(e instanceof Error ? e.message : String(e)))}
    >
      <Icon name="launch" /> Draft in Warpcore
    </Button>
  );
}
