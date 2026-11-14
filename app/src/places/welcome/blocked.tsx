// Blocked states (the briefs' Y-35): what the app shows when it cannot show a workspace at all.
// The shell draws this in the focus frame, with no sidebar, when the service is not running.
// A first version: today's words, as one state with one action.
import { EmptyState } from "@unicron/ui";

/** The service's own words when it isn't running and couldn't be started (app/src-tauri/src/lib.rs). */
const SERVICE_DOWN = /the service isn't running/i;

/** True when a read failed because the service itself is down: nothing in the app can work until it is back. */
export function serviceDown(error: unknown): boolean {
  return !!error && SERVICE_DOWN.test(error instanceof Error ? error.message : String(error));
}

/** The whole app is blocked: what's wrong in the service's words, and the one thing to do. */
export function Blocked({ error, onRetry, retrying }: { error: unknown; onRetry: () => void; retrying?: boolean }) {
  return (
    <EmptyState
      tone="critical"
      overline="Service // not running"
      title="Couldn't read the workspace"
      body={error instanceof Error ? error.message : String(error)}
      actionLabel={retrying ? "Trying again…" : "Try again"}
      onAction={onRetry}
    />
  );
}
