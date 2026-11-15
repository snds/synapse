import { useQuery } from "@tanstack/react-query";
import { useRef } from "react";
import type { EditorHandle } from "@/components/Editor";
import { FileEditor } from "@/places/knowledge/FileEditor";
import { filesQuery } from "@/lib/engine";

/**
 * A rule file in the Library's own editor, inside Settings: the same autosave, the same merge when
 * the file changed elsewhere. Loaded only when a rule is opened, with CodeMirror.
 */
export default function RuleEditor({ path }: { path: string }) {
  const editor = useRef<EditorHandle>(null);
  const files = useQuery(filesQuery);
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <FileEditor path={path} entries={files.data ?? []} editor={editor} onAnswer={() => {}} onSettled={() => {}} onOpenLink={() => {}} />
    </div>
  );
}
