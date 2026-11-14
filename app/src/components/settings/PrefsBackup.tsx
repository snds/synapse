import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import brand from "@brand/brand.json";
import {
  Badge, Button, Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle, Icon, Switch,
} from "@unicron/ui";
import { toast } from "@unicron/ui";
import { Group, Row } from "@/components/settings/Controls";
import { usePref } from "@/components/settings/store";
import { TitleBarDragStrip } from "@/components/TitleBar";
import { api, overviewQuery } from "@/lib/engine";
import { workspaceName } from "@/lib/connections";
import type { BackupChoice, BackupStatus, PrefEntry } from "@/lib/prefs";

/**
 * Preferences sync through the app's own sync (D149, Sean 2026-10-27). A backup in the workspace
 * is optional: it lets a workspace imported from an old account bring its preferences back. The
 * service writes it the same way each time, so an unchanged list never changes the file.
 */
export const backupQuery = { queryKey: ["prefs-backup"], queryFn: () => api<BackupStatus>("prefs_backup_status") };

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

const WORDS: Record<BackupChoice, string> = {
  workspace: "the workspace's preferences",
  combine: "both, keeping this app's where they differ",
  app: "this app's preferences",
};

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
          <div className="flex items-center gap-3 rounded-md bg-accent/40 px-3 py-2 text-xs">
            <Icon name={s.current ? "checkmark--outline" : "recently-viewed"} />
            <span className="flex-1">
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
          <div className="flex items-center gap-3 text-xs text-muted-foreground">
            <span className="flex-1">No backup yet.</span>
            <Button variant="outline" size="sm" disabled={now.isPending} onClick={() => now.mutate()}>Back up now</Button>
          </div>
        )}
      </Row>
    </Group>
  );
}

/** Settings by the names their rows use; any other key reads as its words. */
const NAMES: Record<string, string> = {
  "appearance.theme": "Theme", "appearance.motion": "Motion", "region.language": "Language", "region.formats": "Formats from",
  "region.hour_cycle": "Clock", "region.first_day": "Week starts on", "region.units": "Measurements", "region.currency": "Currency",
  "region.time_zone": "Time zone", "region.extra": "Other regions", "profile.name": "Name", "profile.email": "Email",
  "persona.focus": "Persona in focus", "notify.sync": "Notice when the workspace falls behind", "notify.approvals": "Notice for approvals",
  "notify.upkeep": "Notice from upkeep", "notify.harness": "Notice when a harness run fails", "backup.workspace": "Backup in the workspace",
};
const label = (e: PrefEntry) => {
  const v = typeof e.value === "boolean" ? (e.value ? "on" : "off") : typeof e.value === "string" ? e.value : JSON.stringify(e.value);
  const where = e.scope.kind === "everywhere" ? "" : ` (only ${e.scope.kind} ${"id" in e.scope ? e.scope.id : ""})`;
  return `${NAMES[e.key] ?? e.key.replace(/[._]/g, " ")}: ${v}${where}`;
};

/**
 * Asked once per workspace (D149): the workspace brought preferences this app doesn't have, and
 * nobody has said which to use. Nothing changes until the person picks.
 */
export function PrefsSourcePrompt() {
  const status = useQuery(backupQuery);
  const overview = useQuery(overviewQuery);
  const choose = useChoose();
  const s = status.data;
  if (!s?.ask) return null;
  const name = workspaceName(overview.data?.workspace ?? "");
  const pick = (c: BackupChoice) => choose.mutate(c, { onSuccess: () => toast.success(`Using ${WORDS[c]} for ${name}`) });
  const shown = [...s.missing, ...s.changed];
  return (
    <Dialog open onOpenChange={() => {}}>
      <DialogContent beforeContent={<TitleBarDragStrip />} showCloseButton={false}>
        <DialogHeader>
          <DialogTitle>{name} brought its own preferences</DialogTitle>
          <DialogDescription>
            This workspace has a backup of {brand.name} preferences, perhaps from another account or device. {s.missing.length > 0 && `${s.missing.length} ${s.missing.length === 1 ? "isn't" : "aren't"} set in this app. `}
            {s.changed.length > 0 && `${s.changed.length} ${s.changed.length === 1 ? "is" : "are"} set differently here. `}Which should {name} use?
          </DialogDescription>
        </DialogHeader>
        <ul className="flex max-h-40 flex-col gap-1 overflow-y-auto rounded-md border p-2 text-xs break-words">
          {shown.map((e) => <li key={`${e.key}:${e.scope.kind}:${"id" in e.scope ? e.scope.id : ""}`}>{label(e)}</li>)}
        </ul>
        {/* Three choices wrap on a narrow window, so they sit in a wrapping row of their own. */}
        <div className="flex flex-wrap justify-end gap-2">
          <Button variant="outline" disabled={choose.isPending} onClick={() => pick("app")}>Keep this app's</Button>
          <Button variant="outline" disabled={choose.isPending} onClick={() => pick("combine")}>Combine</Button>
          <Button disabled={choose.isPending} onClick={() => pick("workspace")}>Use the workspace's</Button>
        </div>
        <p className="text-xs text-muted-foreground">
          Combine adds what this app lacks and keeps its own where they differ. You can change this later in Settings → Profile.
        </p>
      </DialogContent>
    </Dialog>
  );
}
