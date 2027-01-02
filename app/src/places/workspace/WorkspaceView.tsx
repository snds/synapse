// The Workspace place (Stage L item L3.10; DESIGN-L §2 place 3, SY-30 to SY-33): everything an
// agent can use, sorted by kind; the summaries agents read first; and each project's context. The
// address says which view: Structure (no `tab`), an item's page (`item`), Summaries, Projects.
import type { ReactNode } from "react";
import { useSearch } from "@tanstack/react-router";
import { AppFrameColumn, AppFrameInset } from "@unicron/ui";
import { PlaceHead } from "@/shared/PlaceHead";
import { ViewsRow } from "@/shared/list-detail";
import { DetailPage } from "./DetailPage";
import { ProjectsTab } from "./ProjectsTab";
import { StructureView } from "./StructureView";
import { SummariesView } from "./SummariesView";

const VIEWS = [
  { id: "structure" as const, label: "Structure" },
  { id: "summaries" as const, label: "Summaries" },
  { id: "projects" as const, label: "Projects" },
];

/** What belongs to one view and goes when the view changes. */
const CLEARS = ["kind", "folder", "source", "item", "from", "summaries", "entry", "project"];

/** The head every view of the place shares: its overline, title, one line, actions, then the views row. */
export function WorkspaceHead({ overline, title, sub, actions, waiting, views = true }: {
  overline: string;
  title: string;
  sub?: string;
  actions?: ReactNode;
  /** The needs-you block under the head. Projects shows its own ask instead (one needs-you shape a screen). */
  waiting?: boolean;
  /** The views row; an item's page leaves it out, as SY-31 draws it. */
  views?: boolean;
}) {
  return (
    <PlaceHead
      overline={overline}
      title={title}
      waiting={waiting}
      actions={actions}
      below={
        <>
          {sub && <p className="type-body pb-4 text-text-secondary">{sub}</p>}
          {views && <ViewsRow label="Workspace's views" views={VIEWS} clears={CLEARS} />}
        </>
      }
    />
  );
}

export function WorkspaceView() {
  const s = useSearch({ from: "/workspace" });
  let body: ReactNode;
  if (s.tab === "projects") body = <ProjectsTab project={s.project} />;
  else if (s.tab === "summaries") body = <SummariesView folder={s.summaries} entry={s.entry} />;
  else if (s.item) body = <DetailPage path={s.item} source={s.from ?? s.source} />;
  else body = <StructureView kind={s.kind} folder={s.folder} source={s.source} />;
  return (
    <AppFrameColumn>
      <div className="flex flex-col gap-8 pb-16">{body}</div>
    </AppFrameColumn>
  );
}

/** The body under a view's head, inset as every place's is. */
export const Inset = ({ children }: { children: ReactNode }) => <AppFrameInset>{children}</AppFrameInset>;
