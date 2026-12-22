// What an editor changed on its own, and the answer to it (the editor guard): its files with what
// broke, the change itself, and Revert, Allow today, Always allow or Fix.
import { AdaptiveMenu, AdaptiveMenuItem, Button, Icon, ListRow, SectionHeader, TruncatedText, useAppFrame } from "@unicron/ui";
import { FileDiffs, splitDiff } from "@/shared/review";
import type { EditorChange } from "@/generated/EditorChange";
import { useEditorAnswers, useEditorDiff, useEditors, type AllowScope } from "@/lib/editors";
import type { DetailAction } from "@/shared/list-detail";
import { plain } from "@/lib/rich";
import { useOpenPeek } from "@/shared/peek";
import { useCostCheck, useDraftFixes } from "./actions";
import { useRemedyContext } from "@/components/Remedies";

/** One editor's answers: the row a desktop draws, and the same ones for a phone's bottom row. */
export function useEditorActions(change: EditorChange | undefined) {
  const { data } = useEditors();
  const { hints } = useRemedyContext();
  const { revert, allow, busy } = useEditorAnswers();
  const draft = useDraftFixes();
  const broken = change?.files.filter((f) => f.broke.length > 0 && !f.deleted) ?? [];
  const checks = [...new Set(broken.flatMap((f) => f.checks))];
  const cost = useCostCheck({ checks, paths: broken.map((f) => f.path) });
  if (!change) return { primary: undefined, secondary: [] as DetailAction[], row: null, slot: null };
  const editor = change.editor;
  // The app's own fix is free and drafted at once; an agent's shows its cost first.
  const mechanical = checks.length > 0 && checks.every((c) => hints.automatic?.includes(c));
  const fix: DetailAction | null = checks.length === 0 ? null : { label: "Fix", icon: "tools", loading: draft.isPending, onSelect: mechanical ? () => draft.mutate(checks) : cost.open };
  const folder = change.folders.length === 1 ? change.folders[0] : "These folders";
  const offered: AllowScope[] = data?.scope_only ? [data.scope] : data?.scope === "workspace" ? ["workspace", "folder"] : ["folder", "workspace"];
  const always = (scope: AllowScope) => () => allow.mutate({ editor, always: true, scope });
  const place = (scope: AllowScope) => (scope === "workspace" ? "Whole workspace" : folder);
  const primary: DetailAction = { label: "Revert", icon: "undo", loading: revert.isPending, disabled: busy, onSelect: () => revert.mutate(editor) };
  const today: DetailAction = { label: "Allow today", icon: "time", disabled: busy, onSelect: () => allow.mutate({ editor, always: false }) };
  // Once it's committed there's nothing to put back, so the fix leads.
  const back = change.revertible;
  return {
    primary: back ? primary : fix ?? today,
    secondary: [
      ...(back && fix ? [fix] : []),
      ...(back || fix ? [today] : []),
      ...offered.map((s): DetailAction => ({ label: `Always allow: ${place(s)}`, icon: "checkmark", disabled: busy, onSelect: always(s) })),
    ],
    slot: fix && !mechanical ? cost.slot : null,
    row: (
      <>
        {back && <Button loading={revert.isPending} disabled={busy} onClick={primary.onSelect}><Icon name="undo" /> Revert</Button>}
        {fix && <Button variant={back ? "secondary" : "default"} loading={fix.loading} onClick={fix.onSelect}><Icon name="tools" /> Fix</Button>}
        <Button variant="secondary" disabled={busy} onClick={today.onSelect}>Allow today</Button>
        {offered.length === 1 ? (
          <Button variant="secondary" disabled={busy} onClick={always(offered[0])}>Always allow</Button>
        ) : (
          <AdaptiveMenu title="Always allow in" trigger={<Button variant="secondary" disabled={busy}>Always allow <Icon name="chevron--down" /></Button>}>
            {offered.map((s) => <AdaptiveMenuItem key={s} icon={s === "folder" ? "folder" : "git--repo"} onSelect={always(s)}>{place(s)}</AdaptiveMenuItem>)}
          </AdaptiveMenu>
        )}
      </>
    ),
  };
}

/** What broke, then the change itself. */
export function EditorFiles({ change }: { change: EditorChange }) {
  const peek = useOpenPeek();
  const diff = useEditorDiff(change.editor);
  const broken = change.files.filter((f) => f.broke.length > 0);
  return (
    <>
      {change.handed_back && <p className="type-body text-text-secondary">Its time is up. The changes stay; these break a rule.</p>}
      {broken.length > 0 && (
        <section className="flex flex-col gap-3">
          <SectionHeader title="What broke" count={broken.length} />
          <ul aria-label="What broke" className="flex flex-col">
            {broken.map((f) => (
              <ListRow
                key={f.path}
                render={<li />}
                size="compact"
                title={<TruncatedText lines={2}>{plain(f.broke.join(" "))}</TruncatedText>}
                meta={f.path}
                metaStyle="plain"
                onClick={f.deleted ? undefined : () => peek("file", f.path)}
              />
            ))}
          </ul>
        </section>
      )}
      {change.revertible && <FileDiffs title={change.editor} change={{ files: diff.data && splitDiff(diff.data.diff), pending: diff.isPending, error: diff.error, retry: () => void diff.refetch() }} />}
    </>
  );
}

/** One of several editors, with its own answers under it. */
export function EditorBlock({ change }: { change: EditorChange }) {
  const frame = useAppFrame();
  const { row, slot } = useEditorActions(change);
  return (
    <section aria-label={change.editor} className="flex flex-col gap-6">
      <h2 className={frame.phone ? "type-title" : "type-group-title"}>{change.editor}</h2>
      <EditorFiles change={change} />
      <div className="flex flex-wrap items-center gap-3">{row}{slot}</div>
    </section>
  );
}
