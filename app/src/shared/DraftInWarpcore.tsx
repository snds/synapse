// "Draft in Warpcore" (D298): asks for the same draft in a new Warpcore chat, where the request
// waits to be sent. Only shown with Warpcore's address known, so Synapse works the same without it.
import { useQuery, useQueryClient } from "@tanstack/react-query";
import brand from "@brand/brand.json";
import { Button, Icon, toast } from "@unicron/ui";
import { LINK_MAX, isAppLink, warpcoreDraftUrl, type DraftAsk } from "@/lib/ask";
import type { ConnectedApps } from "@/lib/connected-apps";
import { api, openUrl } from "@/lib/engine";

/** Warpcore's address on this computer, or null when there is none. */
export function useWarpcoreUrl(): string | null {
  const apps = useQuery({ queryKey: ["connected_apps"], queryFn: () => api<ConnectedApps>("connected_apps"), staleTime: 60_000 });
  return apps.data?.warpcore.url ?? null;
}

/**
 * Opens a Warpcore address. When the system refuses the app's link, the app is gone and left its
 * file behind, so Synapse goes back to how it is without Warpcore.
 */
export function useOpenWarpcore(): (link: string) => void {
  const queries = useQueryClient();
  return (link) =>
    void openUrl(link).catch((e) => {
      if (isAppLink(link) && link.length <= LINK_MAX) {
        queries.setQueryData<ConnectedApps>(["connected_apps"], (was) => was && { warpcore: { ...was.warpcore, url: null } });
        toast.error("Couldn't open Warpcore.");
      } else toast.error(e instanceof Error ? e.message : String(e));
    });
}

export function DraftInWarpcore(ask: DraftAsk) {
  const url = useWarpcoreUrl();
  const open = useOpenWarpcore();
  if (!url) return null;
  return (
    <Button
      type="button"
      variant="secondary"
      disabled={!ask.about.trim()}
      onClick={() => open(warpcoreDraftUrl(url, ask, brand.name))}
    >
      <Icon name="launch" /> Draft in Warpcore
    </Button>
  );
}
