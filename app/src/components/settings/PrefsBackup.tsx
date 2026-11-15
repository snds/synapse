import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import brand from "@brand/brand.json";
import { Badge, Button, Icon, Switch } from "@unicron/ui";
import { toast } from "@unicron/ui";
import { Group, Row } from "@/components/settings/Controls";
import { usePref } from "@/components/settings/store";
import { api, overviewQuery } from "@/lib/engine";
import { workspaceName } from "@/lib/connections";
import type { BackupChoice, BackupStatus } from "@/lib/prefs";
import { backupQuery, CHOICE_WORDS as WORDS } from "@/shell/prefs-question";

/**
 * Preferences sync through the app's own sync (D149, Sean 2026-10-27). A backup in the workspace
 * is optional: it lets a workspace imported from an old account bring its preferences back. The
 * service writes it the same way each time, so an unchanged list never changes the file. The
 * question a workspace's backup raises is the shell's (src/shell/prefs-question.tsx), which also
 * holds the read both share.
 */
export { backupQuery };

function useChoose() {
  const queries = useQueryClient();
  return useMutation({
    mutationFn: (choice: BackupChoice) => api<BackupStatus>("prefs_choose", { choice }),
    onSuccess: (s) => {
      queries.setQueryData(backupQuery.queryKey, s);
      void queries.invalidateQueries({ queryKey: ["prefs"] });
    },
    onError: (e) => toast.error(`Couldn't use those preferences: ${String(e)}`),
  });
}

/** The group on Profile: sync, the backup, and the choice made for this workspace. */
export function SyncAndBackup() {
  const queries = useQueryClient();
  const status = useQuery(backupQuery);
  const on = usePref<boolean>("backup.workspace", false, ["everywhere", "persona", "device"]);
  const overview = useQuery(overviewQuery);
  const name = workspaceName(overview.data?.workspace ?? "");
  const now = useMutation({
    mutationFn: () => api<BackupStatus>("prefs_backup_now"),
    onSuccess: (s) => {
      queries.setQueryData(backupQuery.queryKey, s);
      toast.success(s.written ? `Backed up to ${name}` : "The backup was already up to date");
    },
    onError: (e) => toast.error(String(e)),
  });
  const choose = useChoose();
  const s = status.data;
  return (
    <Group title="Sync and backup" description={`Your preferences follow you through ${brand.name}'s own sync. A backup in the workspace is for later: import this workspace on a new account and your preferences come with it.`}>
      <Row label="Sync between your devices" description="Arrives when devices link to each other (Stage 6). Until then, each device keeps its own list."
        control={<Badge variant="outline"><Icon name="renew" data-icon="inline-start" /> Not linked yet</Badge>} />
      <Row label={`Keep a backup in ${name}`}
        description={
          <>
            Saved as <span className="font-mono">{s?.path ?? ".sy/preferences.json"}</span>, refreshed whenever a sync starts. It only changes when your
            preferences do, so the workspace's history stays quiet.
          </>
        }
        control={
          <Switch aria-label={`Keep a backup in ${name}`} checked={on.value} onCheckedChange={(v: boolean) => {
            on.set(v ? true : undefined);
            if (v) setTimeout(() => void queries.invalidateQueries({ queryKey: backupQuery.queryKey }), 200);
          }} />
        }
      >
        {s?.exists && (
          <div className="flex flex-wrap items-center gap-3 rounded-md bg-accent/40 px-3 py-2 text-xs">
            <Icon name={s.current ? "checkmark--outline" : "recently-viewed"} />
            {/* The words take a line of their own before the buttons squeeze them (a phone's column). */}
            <span className="min-w-0 flex-1 basis-56">
              {s.current
                ? `The backup matches your preferences (${s.count}).`
                : `The backup holds ${s.count} preferences${s.missing.length + s.changed.length > 0 ? `, ${s.missing.length} this app doesn't have and ${s.changed.length} set differently` : ""}.`}
              {s.choice && ` For this workspace you chose ${WORDS[s.choice]}.`}
            </span>
            <Button variant="outline" size="sm" disabled={now.isPending} onClick={() => now.mutate()}>Back up now</Button>
            {!s.current && s.missing.length + s.changed.length > 0 && (
              <Button variant="outline" size="sm" disabled={choose.isPending} onClick={() => choose.mutate("combine")}>Restore what's missing</Button>
            )}
          </div>
        )}
        {s && !s.exists && on.value && (
          <div className="flex flex-wrap items-center gap-3 text-xs text-muted-foreground">
            <span className="min-w-0 flex-1">No backup yet.</span>
            <Button variant="outline" size="sm" disabled={now.isPending} onClick={() => now.mutate()}>Back up now</Button>
          </div>
        )}
      </Row>
    </Group>
  );
}
