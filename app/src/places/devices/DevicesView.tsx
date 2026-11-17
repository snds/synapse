// Devices: the view its address names. Pairing a phone (SY-73) by default; `?view=recovery` is
// the recovery kit (SY-74).
import { useSearch } from "@tanstack/react-router";
import { PairView } from "./PairView";
import { RecoveryView } from "./RecoveryView";

export function DevicesView() {
  const { view } = useSearch({ from: "/devices" });
  return view === "recovery" ? <RecoveryView /> : <PairView />;
}
