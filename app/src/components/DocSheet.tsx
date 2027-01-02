import { lazy, Suspense } from "react";
import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { buttonVariants, Icon, Spinner, cn } from "@unicron/ui";
import { DetailSheet } from "@/components/DetailSheet";
import { api, type RefDoc } from "@/lib/engine";

// The Library's editor, loaded when a doc first opens, as the Library loads it.
const Editor = lazy(() => import("@/components/Editor").then((m) => ({ default: m.Editor })));

const nothing = () => {};

/**
 * A doc an ask refers to, opened beside the checklist (plan 14 §12.5, A6.2), at the standard width
 * so the checklist stays readable next to it: rendered as the
 * Library renders it, read-only, scrolled to the heading or `<a name>` the link names, with that
 * line marked. A missing anchor opens at the top and says so. "Open in Knowledge" goes to the full
 * page, at the same place.
 */
export function DocSheet({ project, reference, onClose }: { project: string; reference: string | null; onClose: () => void }) {
  const q = useQuery({
    queryKey: ["ask_ref", project, reference],
    queryFn: () => api<RefDoc>("ask_ref", { path: project, ref: reference }),
    enabled: !!reference,
    staleTime: 30_000,
  });
  const d = q.data;
  const name = d?.file.split("/").pop() ?? reference ?? "";
  const missing = !!d?.anchor && d.line == null;
  return (
    <DetailSheet
      open={!!reference}
      onClose={onClose}
      kind={d?.place === "checkout" ? "Doc · in the project's repository" : "Doc"}
      title={name}
      description={d && <span className="font-mono break-all">{d.place === "checkout" ? `${d.dir}/${d.file}` : d.file}{d.anchor ? `#${d.anchor}` : ""}</span>}
      webPath={d?.place === "workspace" ? d.file : undefined}
      actions={
        d?.place === "workspace" && (
          <Link to="/library" search={{ file: d.file, item: d.anchor && !missing ? d.anchor : undefined }} className={cn(buttonVariants({ variant: "outline" }))}>
            <Icon name="launch" /> Open in Knowledge
          </Link>
        )
      }
    >
      <div className="flex h-full min-h-0 flex-col">
        {q.isPending && <p className="flex items-center gap-2 px-4 py-3 text-sm text-muted-foreground"><Spinner /> Opening the doc…</p>}
        {q.isError && <p className="px-4 py-3 text-sm text-danger-text">Couldn't open it: {String(q.error)}</p>}
        {missing && (
          <p role="status" className="flex items-start gap-1.5 bg-message-warning px-4 py-2 text-sm text-message-warning-ink">
            <Icon name="warning--alt" data-icon="inline-start" />
            <span>
              “#{d.anchor}” isn't in this doc, so it opens at the top. <span className="font-mono">sy asks check</span> lists it too.
            </span>
          </p>
        )}
        {d && (
          <div className="min-h-0 flex-1">
            <Suspense fallback={<p className="flex items-center gap-2 px-4 py-3 text-sm text-muted-foreground"><Spinner /> Opening the doc…</p>}>
              <Editor
                ref={null}
                path={d.file}
                text={d.text}
                ending={d.text.includes("\r\n") ? "\r\n" : "\n"}
                readOnly
                highlightLine={d.line}
                onChange={nothing}
                onSave={nothing}
                onOpenLink={nothing}
                linkNames={() => []}
              />
            </Suspense>
          </div>
        )}
      </div>
    </DetailSheet>
  );
}
