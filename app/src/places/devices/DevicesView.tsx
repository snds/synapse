// Devices: the view its address names. The device list (SY-70) by default; `?view=pair` pairs a
// phone (SY-73); `?view=recovery` is the recovery kit (SY-74).
import { useSearch } from "@tanstack/react-router";
import { DevicesListView } from "./DevicesListView";
import { PairView } from "./PairView";
import { RecoveryView } from "./RecoveryView";

export function DevicesView() {
  const { view } = useSearch({ from: "/devices" });
  return view === "recovery" ? <RecoveryView /> : view === "pair" ? <PairView /> : <DevicesListView />;
}
