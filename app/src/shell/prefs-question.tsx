// The preferences question (D149; the briefs' Y-04): a workspace brought preferences this app
// lacks, or sets differently, and nobody has said which to use. Asked once per workspace. It
// cannot be dismissed: nothing changes until the person picks, and the choice that changes
// nothing ("Keep this app's") is the one already chosen.
import { useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { AdaptiveDialog, Button, FieldRow, RadioGroup, RadioRow, toast } from "@unicron/ui";
import { workspaceName } from "@/lib/connections";
import { api, overviewQuery } from "@/lib/engine";
import type { BackupChoice, BackupStatus, PrefEntry } from "@/lib/prefs";
import { scopeWords, valueWords } from "@/lib/prefs-words";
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
const idOf = (e: PrefEntry) => `${e.key}:${e.scope.kind}:${"id" in e.scope ? e.scope.id : ""}`;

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
  const [choice, setChoice] = useState<BackupChoice>("app");
  // Focus starts on the choice already made, the one that changes nothing, not on the list above it.
  const keep = useRef<HTMLElement>(null);
  const name = workspaceName(overview.data?.workspace ?? "");
  // Scopes read by name: the persona's label and "this device", never their ids.
  const personas = usePersonas();
  const { ctx } = usePrefs();
  const names = { persona: (id: string) => personas.data?.find((p) => p.id === id)?.label, device: ctx.device };
  const choose = useMutation({
    mutationFn: (c: BackupChoice) => api<BackupStatus>("prefs_choose", { choice: c }),
    onSuccess: (s, c) => {
      queries.setQueryData(backupQuery.queryKey, s);
      void queries.invalidateQueries({ queryKey: ["prefs"] });
      toast(`Using ${CHOICE_WORDS[c]} for ${name}`);
    },
  });
  const s = status.data;
  if (!s?.ask) return null;
  const shown = [...s.missing, ...s.changed];
  return (
    <AdaptiveDialog
      open
      // Nothing closes it but an answer: no close button, and a press outside or Esc changes nothing.
      onOpenChange={() => {}}
      closeOnOutsideClick={false}
      showCloseButton={false}
      size="form"
      height="full"
      initialFocus={keep}
      overline={`Preferences // ${name}`}
      title={`${name} brought its own preferences`}
      description={differenceLine(s.missing.length, s.changed.length)}
      footer={
        <Button loading={choose.isPending} onClick={() => choose.mutate(choice)}>
          Use these
        </Button>
      }
    >
      <div className="flex flex-col gap-6">
        {/* Each setting the workspace brought: its name, its value there, and where it applies. */}
        <div role="list" aria-label="What the workspace brought" tabIndex={0} className="max-h-52 overflow-y-auto rule-b outline-none focus-visible:ring-2 focus-visible:ring-ring">
          {shown.map((e) => (
            <div role="listitem" key={idOf(e)}>
              <FieldRow label={nameOf(e)} meta={scopeWords(e.scope, names)}>{valueWords(e.key, e.value)}</FieldRow>
            </div>
          ))}
        </div>
        <RadioGroup aria-label="Which preferences to use" value={choice} onValueChange={(v) => setChoice(v as BackupChoice)}>
          <RadioRow ref={keep} value="app" label="Keep this app's" />
          <RadioRow value="combine" label="Combine" description="Adds what this app lacks and keeps its own where they differ." />
          <RadioRow value="workspace" label="Use the workspace's" rule="top" />
        </RadioGroup>
        {choose.isError && (
          <p role="alert" className="type-caption text-critical-text">
            Nothing was changed: {choose.error instanceof Error ? choose.error.message : String(choose.error)}
          </p>
        )}
        <p className="type-caption text-text-secondary">You can change this later in Settings › Profile.</p>
      </div>
    </AdaptiveDialog>
  );
}
