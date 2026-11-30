import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { toast } from "@unicron/ui";
import { AutoCheckSwitch, UpdateStatusRow } from "@unicron/ui";
import brand from "@brand/brand.json";
import { Group, SettingsPage } from "@/components/settings/Controls";
import { IN_APP, openUrl } from "@/lib/engine";
import { RemoveApp } from "@/components/settings/RemoveApp";
import { errorText, isStatus, runUpdate, updates, updateStatusQuery, type UpdateAction, type UpdateClient } from "@/lib/updates";

/**
 * Settings → About (U4): unicron's update rows (`UpdateStatusRow`, `AutoCheckSwitch`) in the
 * Updates card. They show the version and where updates come from, one status line, Check for
 * updates, Restart to update once a build is ready (Reload app otherwise), and the switch for the
 * automatic check. Their default words are this app's ("every five minutes", "builds made on this
 * Mac"); `updates.test.ts` holds them there. An error from a click shows under the buttons.
 */
export function AboutSection({ client = updates }: { client?: UpdateClient }) {
  const queries = useQueryClient();
  const status = useQuery(updateStatusQuery);
  const [error, setError] = useState<string | null>(null);
  const take = (v: unknown) => {
    if (isStatus(v)) queries.setQueryData(updateStatusQuery.queryKey, v);
  };
  const run = (p: Promise<unknown>) => {
    setError(null);
    p.then(take, (e) => setError(errorText(e)));
  };
  const act = (a: UpdateAction) => run(runUpdate(client, a));
  const app = brand.name;
  const s = status.data;
  return (
    <SettingsPage title="About" description={`The version of ${app} on this device, and its updates.`}>
      {!s ? (
        <p role="status" className={status.error ? "text-sm text-danger-text" : "text-sm text-muted-foreground"}>
          {status.error ? `Couldn't read the update status: ${errorText(status.error)}` : "Reading the update status…"}
        </p>
      ) : (
        <Group title="Updates">
          {/* Padded as Settings' own rows are (Row's p-4); the card draws the lines between. */}
          <div className="p-4">
            <UpdateStatusRow
              status={s}
              appName={app}
              onCheck={() => act("check")}
              onRestart={() => act("restart")}
              onReload={() => act("reload")}
              // A web view won't open the release page itself, so the app hands it to the shell; a browser opens it in a tab.
              onOpenLink={IN_APP ? (url) => void openUrl(url).catch((e) => toast.error(errorText(e))) : undefined}
              restartNote={`Restarting closes ${app} and its background service, then opens both again.`}
              error={error}
            />
          </div>
          {s.enabled && (
            <div className="p-4">
              <AutoCheckSwitch status={s} onCheckedChange={(on) => run(client.setAuto(on))} />
            </div>
          )}
        </Group>
      )}
      <RemoveApp />
    </SettingsPage>
  );
}
