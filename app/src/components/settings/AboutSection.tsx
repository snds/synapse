import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Button, Icon, Switch } from "@unicron/ui";
import brand from "@brand/brand.json";
import { Group, Row, SettingsPage } from "@/components/settings/Controls";
import {
  aboutControls, channelName, errorText, isStatus, runUpdate, updateLine, updates, updateStatusQuery,
  type UpdateAction, type UpdateClient, type UpdateStatus,
} from "@/lib/updates";

/**
 * Settings → About (U4): the version and where updates come from, one status line, Check for
 * updates, Restart to update once a build is ready (Reload app otherwise), and the switch for the
 * automatic check. An error from a click shows under the buttons.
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
  const app = brand.name;
  const s = status.data;
  return (
    <SettingsPage title="About" description={`The version of ${app} on this device, and its updates.`}>
      {!s ? (
        <p role="status" className={status.error ? "text-sm text-danger-text" : "text-sm text-muted-foreground"}>
          {status.error ? `Couldn't read the update status: ${errorText(status.error)}` : "Reading the update status…"}
        </p>
      ) : (
        <AboutGroups s={s} app={app} error={error} onAction={(a) => run(runUpdate(client, a))} onAuto={(on) => run(client.setAuto(on))} />
      )}
    </SettingsPage>
  );
}

function AboutGroups({ s, app, error, onAction, onAuto }: {
  s: UpdateStatus;
  app: string;
  error: string | null;
  onAction: (a: UpdateAction) => void;
  onAuto: (on: boolean) => void;
}) {
  const c = aboutControls(s);
  return (
    <>
      <Group title="Version">
        <Row label={`${app} ${s.version}`} description={`Updates come from ${channelName(s)}.`} />
      </Group>
      <Group title="Updates">
        <Row
          label="Status"
          description={
            <span role="status" aria-live="polite" className={s.state === "failed" ? "text-danger-text" : undefined}>
              {updateLine(s, app)}
            </span>
          }
          control={
            <span className="flex flex-wrap items-center justify-end gap-2">
              <Button size="sm" variant="outline" disabled={c.check.disabled} onClick={() => onAction("check")}>
                <Icon name="refresh" data-icon="inline-start" />
                Check for updates
              </Button>
              {c.restart && (
                <Button size="sm" onClick={() => onAction("restart")}>
                  <Icon name="restart_alt" data-icon="inline-start" />
                  Restart to update
                </Button>
              )}
              {c.reload && (
                <Button size="sm" variant="ghost" onClick={() => onAction("reload")}>
                  <Icon name="replay" data-icon="inline-start" />
                  Reload app
                </Button>
              )}
            </span>
          }
        >
          {c.restart && <p className="text-xs text-muted-foreground">Restarting closes {app} and its background service, then opens both again.</p>}
          {error && <p role="alert" className="text-sm text-danger-text">{error}</p>}
        </Row>
        {c.auto && (
          <Row
            label="Check automatically"
            htmlFor="update-auto"
            description="When the app opens, and every six hours."
            control={<Switch id="update-auto" checked={s.auto_check} onCheckedChange={(on: boolean) => onAuto(on)} />}
          />
        )}
      </Group>
    </>
  );
}
