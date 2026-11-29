// Whether the service is running (tray design G7). The app counts what its event relay sees: a
// single stop heals by itself, so only a failed start ("stopped") or a second stop within the
// hour ("keeps stopping") is shown, with Restart or Repair. See app/src-tauri/src/service_health.rs.
import { queryOptions, type QueryClient } from "@tanstack/react-query";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { IN_APP } from "./engine";

export type ServiceState = { state: "running" } | { state: "stopped"; at: number | null } | { state: "keeps-stopping"; at: number };

const RUNNING: ServiceState = { state: "running" };

export const serviceStateQuery = queryOptions({
  queryKey: ["service-state"],
  queryFn: () => (IN_APP ? invoke<ServiceState>("service_state") : Promise.resolve(RUNNING)),
  staleTime: Infinity,
});

/** Keeps the query current from the app's `sy:service` event. */
export function followService(queries: QueryClient): void {
  if (!IN_APP) return;
  void listen<ServiceState>("sy:service", (e) => queries.setQueryData(serviceStateQuery.queryKey, e.payload));
}

/** Restart, or Repair after a second stop. Everything the window reads is read again after. */
export async function recover(queries: QueryClient, how: "restart" | "repair"): Promise<void> {
  if (!IN_APP) return;
  const next = await invoke<ServiceState>(how === "repair" ? "service_repair" : "service_restart");
  queries.setQueryData(serviceStateQuery.queryKey, next);
  await queries.invalidateQueries();
}
