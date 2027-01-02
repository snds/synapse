// Whether the Ask first layer is open, for the parts that leave the calls to it while it is: the
// needs-you block and the phone's strip (the briefs' Y-04: never two needs-you shapes for one thing).
import { useSyncExternalStore } from "react";
import { approvalsLayerOpen, onApprovalsLayerChange } from "@/lib/approvals";

export function useAskFirstOpen(): boolean {
  return useSyncExternalStore(onApprovalsLayerChange, approvalsLayerOpen, () => false);
}
