// The blocked state's words (G7), plain so `npm test` reads them without React.

/** The service's own words when it isn't running and couldn't be started (app/src-tauri/src/lib.rs). */
const SERVICE_DOWN = /the service (isn't running|didn't start)|can't start the service/i;

/** True when a read failed because the service itself is down: nothing in the app can work until it is back. */
export function serviceDown(error: unknown): boolean {
  return !!error && SERVICE_DOWN.test(error instanceof Error ? error.message : String(error));
}

/** The words for the blocked state: what happened, and the one thing to do. Plain, so tests read it. */
export function blockedWords(name: string, keepsStopping: boolean): { title: string; body: string; action: "Restart" | "Repair" } {
  return keepsStopping
    ? { title: `${name} keeps stopping`, body: "It stopped twice in the last hour. Repair sets up the login item again, then restarts it.", action: "Repair" }
    : { title: `${name} stopped`, body: "Checks and sync are paused until it's running again.", action: "Restart" };
}
