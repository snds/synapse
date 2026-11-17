// Devices: the view its address names. The device list (SY-70) by default; `?view=pair` pairs a
// phone (SY-73); `?view=recovery` is the recovery kit (SY-74); `?view=sync` is sync and transport
// (SY-71); `?view=server` is the home server (SY-72).
import { useSearch } from "@tanstack/react-router";
import { DevicesListView } from "./DevicesListView";
import { PairView } from "./PairView";
import { RecoveryView } from "./RecoveryView";
import { ServerView } from "./ServerView";
import { SyncView } from "./SyncView";

export function DevicesView() {
  const { view } = useSearch({ from: "/devices" });
  if (view === "sync") return <SyncView />;
  if (view === "server") return <ServerView />;
  return view === "recovery" ? <RecoveryView /> : view === "pair" ? <PairView /> : <DevicesListView />;
}
