// What Clean-up reads from the service (L6.10, SY-53): the scan, and with the newest import the
// suggestions for its unsure items. Every change is a proposal (`cleanup_archive`,
// `cleanup_propose`); a keep is the person's word, kept in the app's data folder.
import { queryOptions } from "@tanstack/react-query";
import { api } from "@/lib/engine";
import type { CleanupView } from "./model";

/** The newest import through the holding area, when there is one. */
async function newestImport(): Promise<string | undefined> {
  try {
    const list = await api<{ id: string }[]>("holding_list");
    return list[0]?.id;
  } catch {
    return undefined;
  }
}

export const cleanupQuery = queryOptions({
  queryKey: ["cleanup"],
  queryFn: async () => {
    const holding = await newestImport();
    return api<CleanupView>("cleanup_scan", holding ? { holding } : {});
  },
  staleTime: 60_000,
});
