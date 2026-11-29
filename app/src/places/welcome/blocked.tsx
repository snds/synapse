// Blocked states (the briefs' Y-35): what the app shows when it cannot show a workspace at all.
// The shell draws this in the focus frame, with no sidebar, when the service is not running.
// G7 (tray design, 2026-11-28): plain words and one action, Restart, or Repair after a second stop
// within the hour. The service's own words stay one click away, under "Show details".
import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import brand from "@brand/brand.json";
import { EmptyState } from "@unicron/ui";
import { recover, serviceStateQuery } from "@/lib/service";
import { blockedWords } from "./blocked-words";

export { serviceDown } from "./blocked-words";

/** The whole app is blocked: what's wrong in plain words, and the one thing to do. */
export function Blocked({ error, onRetry, retrying }: { error: unknown; onRetry: () => void; retrying?: boolean }) {
  const queries = useQueryClient();
  const service = useQuery(serviceStateQuery).data;
  const [busy, setBusy] = useState(false);
  const [details, setDetails] = useState(false);
  const words = blockedWords(brand.name, service?.state === "keeps-stopping");
  const act = async () => {
    setBusy(true);
    try {
      await recover(queries, words.action === "Repair" ? "repair" : "restart");
    } catch {
      // What failed shows under "Show details" after the retry.
    } finally {
      setBusy(false);
      onRetry();
    }
  };
  const raw = error instanceof Error ? error.message : error ? String(error) : "";
  return (
    <div className="flex flex-col gap-3">
      <EmptyState
        tone="critical"
        title={words.title}
        body={words.body}
        actionLabel={busy || retrying ? (words.action === "Repair" ? "Repairing…" : "Restarting…") : words.action}
        onAction={() => void act()}
      />
      {raw && (
        <div className="type-support text-muted-foreground">
          <button type="button" className="underline underline-offset-2" aria-expanded={details} onClick={() => setDetails((d) => !d)}>
            {details ? "Hide details" : "Show details"}
          </button>
          {details && <p className="selectable mt-1">{raw}</p>}
        </div>
      )}
    </div>
  );
}
