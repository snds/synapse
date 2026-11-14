// Knowledge's kind of peek (the briefs' Y-03): a file, read where you are. It shows the file as
// Knowledge shows it, read-only; "Open in Knowledge" goes to it for editing.
import { lazy, Suspense } from "react";
import { useQuery } from "@tanstack/react-query";
import { Banner, Skeleton } from "@unicron/ui";
import { fileQuery } from "@/lib/engine";
import { definePeeks, Peek, PeekPending } from "@/shared/peek";

// Knowledge's editor, loaded when a file first opens, as Knowledge loads it.
const Editor = lazy(() => import("@/components/Editor").then((m) => ({ default: m.Editor })));
const nothing = () => {};

function FilePeek({ id: path }: { id: string }) {
  const q = useQuery(fileQuery(path));
  if (q.isPending) return <PeekPending />;
  const name = path.split("/").pop() ?? path;
  const text = q.data?.file?.text;
  return (
    <Peek title={name} overline={<>File // <span className="normal-case">{path}</span></>} webPath={path}>
      {q.isError ? (
        <Banner tone="critical" title="Couldn't open the file" body={q.error instanceof Error ? q.error.message : String(q.error)} />
      ) : text === undefined ? (
        <Banner tone="info" title="That item isn't here any more." />
      ) : (
        <div className="h-full min-h-96">
          <Suspense fallback={<Skeleton />}>
            <Editor
              ref={null}
              path={path}
              text={text}
              ending={q.data?.file?.ending ?? "\n"}
              readOnly
              onChange={nothing}
              onSave={nothing}
              onOpenLink={nothing}
              linkNames={() => []}
            />
          </Suspense>
        </div>
      )}
    </Peek>
  );
}

export default definePeeks([{ kind: "file", label: "File", section: "Knowledge", to: (id) => ({ to: "/library", search: { file: id } }), Body: FilePeek }]);
