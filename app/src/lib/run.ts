// Following a short agent run (the bridge's `bridge_run`) to its end.
import type { BridgeRun } from "@/generated/BridgeRun";
import { api } from "@/lib/engine";

/** The longest a screen waits for a short run. */
const LIMIT_MS = 120_000;

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

/** Waits for `started` to end; false when it takes longer than a screen should wait. */
export async function followRun(started: BridgeRun): Promise<boolean> {
  const until = Date.now() + LIMIT_MS;
  for (let run = started; run.state === "running"; run = await api<BridgeRun>("bridge_run", { id: run.id })) {
    if (Date.now() > until) return false;
    await wait(800);
  }
  return true;
}
