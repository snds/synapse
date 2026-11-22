// The preferences question (D149; the briefs' Y-04): a workspace brought preferences this app
// lacks, or sets differently, and nobody has said which to use. Asked once per workspace.
//
// Sean, 2026-11-21, on the first version: "accepting these settings says to me that my entire app
// will be in German", and it couldn't be closed or changed setting by setting. So now:
// - each row shows the value that will apply, with the other one under it, and a switch to take
//   the workspace's; every switch starts off, so nothing changes unless you turn one on;
// - the button says what pressing it does ("Keep my settings", "Use 1 setting from the workspace");
// - closing it (the close button or Esc) keeps this app's settings, the choice that changes nothing.
import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { AdaptiveDialog, Button, FieldRow, Switch, toast } from "@unicron/ui";
import { workspaceName } from "@/lib/connections";
import { api, overviewQuery } from "@/lib/engine";
import type { BackupChoice, BackupStatus, PrefEntry } from "@/lib/prefs";
import { scopeWords, valueWords } from "@/lib/prefs-words";
import { answerOf, buttonWords, doneWords, placeId, preset, yoursWords } from "@/lib/prefs-pick";
import { usePersonas, usePrefs } from "@/components/settings/store";

/**
 * The workspace's backup of preferences, and whether it differs from this app's (D149; Sean,
 * 2026-10-27). Settings › Profile reads the same answer for its "Sync and backup" group.
 */
export const backupQuery = { queryKey: ["prefs-backup"], queryFn: () => api<BackupStatus>("prefs_backup_status") };

/** A choice as the toast names it: "Using this app's preferences for {workspace}". */
export const CHOICE_WORDS: Record<BackupChoice, string> = {
  workspace: "the workspace's preferences",
  combine: "both, keeping this app's where they differ",
  app: "this app's preferences",
  pick: "the settings you picked, and this app's for the rest",
};

/** Settings by the names their rows use; any other key reads as its words. */
const NAMES: Record<string, string> = {
  "appearance.theme": "Theme", "appearance.motion": "Motion", "region.language": "Language", "region.formats": "Formats from",
  "region.hour_cycle": "Clock", "region.first_day": "Week starts on", "region.units": "Measurements", "region.currency": "Currency",
  "region.time_zone": "Time zone", "region.extra": "Other regions", "profile.name": "Name", "profile.email": "Email",
  "persona.focus": "Persona in focus", "notify.sync": "Notice when the workspace falls behind", "notify.approvals": "Notice for approvals",
  "notify.upkeep": "Notice from upkeep", "notify.harness": "Notice when a harness run fails", "backup.workspace": "Backup in the workspace",
};
const nameOf = (e: PrefEntry) => NAMES[e.key] ?? e.key.replace(/[._]/g, " ");

/** How many settings this app lacks and how many it sets differently, in one line. */
export function differenceLine(missing: number, changed: number): string {
  const lacks = missing === 0 ? "" : `${missing} ${missing === 1 ? "setting isn't" : "settings aren't"} set in this app`;
  const differs = changed === 0 ? "" : `${changed} ${changed === 1 ? "is" : "are"} set differently here`;
  if (lacks && differs) return `${lacks}, and ${differs}.`;
  return `${lacks || `${changed} ${changed === 1 ? "setting is" : "settings are"} set differently here`}.`;
}

export function PrefsQuestion() {
  const queries = useQueryClient();
  const status = useQuery(backupQuery);
  const overview = useQuery(overviewQuery);
  // Every switch starts off: nothing the workspace brought applies unless you turn it on.
  const [taken, setTaken] = useState<Set<string>>(new Set());
  const name = workspaceName(overview.data?.workspace ?? "");
  // Scopes read by name: the persona's label and "this device", never their ids.
  const personas = usePersonas();
  const { ctx, entries: app } = usePrefs();
  const names = { persona: (id: string) => personas.data?.find((p) => p.id === id)?.label, device: ctx.device };
  const s = status.data;
  const shown = s ? [...s.missing, ...s.changed] : [];
  const choose = useMutation({
    mutationFn: (keep: boolean) => api<BackupStatus>("prefs_choose", keep ? { choice: "app" } : answerOf(shown, taken)),
    onSuccess: (fresh, keep) => {
      queries.setQueryData(backupQuery.queryKey, fresh);
      void queries.invalidateQueries({ queryKey: ["prefs"] });
      toast(doneWords(keep ? 0 : taken.size, name));
    },
  });
  if (!s?.ask) return null;
  const flip = (id: string, on: boolean) => setTaken((t) => { const n = new Set(t); if (on) n.add(id); else n.delete(id); return n; });
  return (
    <AdaptiveDialog
      open
      // Closing it (its close button or Esc) keeps this app's settings, which changes nothing. A press
      // outside does nothing, so a stray click never answers.
      onOpenChange={(open) => { if (!open && !choose.isPending) choose.mutate(true); }}
      closeOnOutsideClick={false}
      size="form"
      height="full"
      overline={`Preferences // ${name}`}
      title={`${name} brought its own preferences`}
      description={`${differenceLine(s.missing.length, s.changed.length)} Nothing changes unless you switch a setting on.`}
      footer={
        <Button loading={choose.isPending} onClick={() => choose.mutate(taken.size === 0)}>
          {buttonWords(taken.size)}
        </Button>
      }
    >
      <div className="flex flex-col gap-6">
        {/* Quick choices: they only set the switches below, which you can still change one by one. */}
        <div className="flex flex-wrap gap-2" role="group" aria-label="Quick choices">
          <Button variant="ghost" size="sm" onClick={() => setTaken(preset("none", s.missing, s.changed))}>Keep all mine</Button>
          {s.missing.length > 0 && s.changed.length > 0 && (
            <Button variant="ghost" size="sm" onClick={() => setTaken(preset("missing", s.missing, s.changed))}>Add only what I haven't set</Button>
          )}
          <Button variant="ghost" size="sm" onClick={() => setTaken(preset("all", s.missing, s.changed))}>Take all of the workspace's</Button>
        </div>
        {/* Each setting: the value that will apply, the other one under it, and a switch to take the workspace's. */}
        <div role="list" aria-label="What the workspace brought" className="rule-b">
          {shown.map((e) => {
            const id = placeId(e);
            const on = taken.has(id);
            const label = nameOf(e);
            const theirs = valueWords(e.key, e.value);
            const yours = yoursWords(app, e);
            return (
              <div role="listitem" key={id}>
                <FieldRow
                  label={label}
                  meta={scopeWords(e.scope, names)}
                  description={on ? `Yours now: ${yours}` : `The workspace's: ${theirs}`}
                  action={<Switch aria-label={`Use the workspace's ${label.toLowerCase()} (${theirs})`} checked={on} onCheckedChange={(v: boolean) => flip(id, v)} />}
                >
                  {on ? theirs : yours}
                </FieldRow>
              </div>
            );
          })}
        </div>
        {choose.isError && (
          <p role="alert" className="type-caption text-critical-text">
            Nothing was changed: {choose.error instanceof Error ? choose.error.message : String(choose.error)}
          </p>
        )}
        <p className="type-caption text-text-secondary">Closing this keeps your settings. You can change them later in Settings › Profile.</p>
      </div>
    </AdaptiveDialog>
  );
}
