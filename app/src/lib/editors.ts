// The editor guard (crates/sy-service/src/editors.rs): what editors changed on their own, and the
// person's answer: revert, allow until the end of the day, or always allow.
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { toast } from "@unicron/ui";
import type { EditorAllow } from "@/generated/EditorAllow";
import type { EditorChange } from "@/generated/EditorChange";
import { api } from "@/lib/engine";
import { counted } from "@/lib/remedy";

/** The check its issues carry. */
export const EDITORS = "editors.changed";

export type AllowScope = "folder" | "workspace";
export type Editors = { changes: EditorChange[]; allow: EditorAllow[]; scope: AllowScope; scope_only: boolean };

export const useEditors = () => useQuery({ queryKey: ["editors"], queryFn: () => api<Editors>("editors") });

export const useEditorDiff = (editor: string) =>
  useQuery({ queryKey: ["editors", "diff", editor], queryFn: () => api<{ diff: string }>("editor_diff", { editor }) });

type Applied = { id: string; commit_error?: string };

/** The answers. Each is written at once and says so in a toast whose Undo takes it back. */
export function useEditorAnswers() {
  const queries = useQueryClient();
  const settled = () => void Promise.all(["editors", "overview", "findings"].map((k) => queries.invalidateQueries({ queryKey: [k] })));
  const undo = (id: string | null) =>
    id ? { action: { label: "Undo", onClick: () => void api("undo", { id }).then(settled, (e: unknown) => toast.error(`Couldn't undo: ${words(e)}`)) } } : undefined;
  const onError = (e: unknown) => toast.error(`Nothing was written: ${words(e)}`);
  const revert = useMutation({
    mutationFn: (editor: string) => api<{ undo: string | null; files: number }>("editor_revert", { editor }),
    onSuccess: (r) => { settled(); toast.success(`${counted(r.files, "file")} put back`, undo(r.undo)); },
    onError,
  });
  const allow = useMutation({
    mutationFn: (a: { editor: string; always: boolean; scope?: AllowScope }) => api<Applied>("editor_allow", a),
    onSuccess: (r, a) => { settled(); toast.success(a.always ? `${a.editor} is always allowed` : `${a.editor} is allowed today`, undo(r.id)); },
    onError,
  });
  const end = useMutation({
    mutationFn: (a: EditorAllow) => api<Applied>("editor_allow_end", { editor: a.editor, paths: a.paths }),
    onSuccess: (r, a) => { settled(); toast.success(`${a.editor} is no longer allowed`, undo(r.id)); },
    onError,
  });
  return { revert, allow, end, busy: revert.isPending || allow.isPending || end.isPending };
}

const words = (e: unknown) => (e instanceof Error ? e.message : String(e));

/** Where an allow reaches, in words: `copilot/skills/**` is "copilot/skills". */
export const reach = (paths: string[]) => (paths.includes("**") ? "Whole workspace" : paths.map((p) => p.replace(/\/\*\*$/, "")).join(", "));
