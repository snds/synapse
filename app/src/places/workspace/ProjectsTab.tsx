// Projects (SY-33, Stage L item L3.10; the checks are L3.6, the asks L3.9, the corrections L3.7):
// each project's context kept tidy without Synapse taking over its work. The one owner-only ask
// leads, as the screen's single needs-you block, because it is the only thing here that waits on
// the person. Below it, the four context checks say what was found, and the changes table lists
// each correction Synapse made with the rule it serves and when its notice went out, so nothing
// moves silently. The list on the left keeps each project's state in words.
import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import {
  Button, ListRow, NeedsYou, SectionHeader, Table, TableBody, TableCell, TableHead, TableHeader, TableRow, useAppFrame,
} from "@unicron/ui";
import brand from "@brand/brand.json";
import type { ProjectChecks } from "@/generated/ProjectChecks";
import { projectChecksQuery } from "@/lib/engine";
import { ListRead } from "@/shared/list-states";
import { useChat } from "@/shell/chat/ChatPanel";
import { correctionsQuery } from "../checks/corrections/queries";
import { askTitle, checkRows, noticeWords, projectCorrections, projectLine, projectName, projectOrder } from "./model";
import { Inset, WorkspaceHead } from "./WorkspaceView";

/** The chosen project's page: its ask, its checks, and what Synapse changed in it. */
function Project({ p }: { p: ProjectChecks }) {
  const chat = useChat();
  const navigate = useNavigate();
  // The chat is scoped by the address, so the project is put in it before the chat opens.
  const answer = () => {
    void navigate({ to: "/workspace", search: (prev) => ({ ...prev, tab: "projects" as const, project: p.project.folder }), replace: true });
    chat.setOpen(true);
  };
  const corrections = useQuery(correctionsQuery);
  const [later, setLater] = useState<Set<string>>(new Set());
  const asks = p.asks.filter((a) => !later.has(a.id));
  const first = asks[0];
  const changed = projectCorrections(corrections.data?.corrections ?? [], p.project.folder);
  const rows = checkRows(p);
  return (
    <div className="flex min-w-0 flex-col gap-8">
      {first && (
        <NeedsYou
          title={askTitle(p.project.folder, asks.length)}
          body={first.question}
          action={<Button variant="needs-you" onClick={answer}>Answer in chat</Button>}
          secondaryAction={<Button variant="needs-you-text" onClick={() => setLater((s) => new Set(s).add(first.id))}>Later</Button>}
        />
      )}
      <section aria-label="Context checks" className="flex flex-col gap-3">
        <SectionHeader title="Context checks" count={rows.length} />
        <Table label={`Context checks for ${projectName(p.project.folder)}`}>
          <colgroup>
            <col className="w-36" />
            <col />
            <col className="w-36" />
          </colgroup>
          <TableHeader>
            <TableRow>
              <TableHead>Check</TableHead>
              <TableHead>What {brand.name} found</TableHead>
              <TableHead>Result</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {rows.map((r) => (
              <TableRow key={r.label}>
                <TableCell>{r.label}</TableCell>
                <TableCell>{r.found}</TableCell>
                <TableCell>{r.result}</TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </section>
      <section aria-label={`What ${brand.name} changed`} className="flex flex-col gap-3">
        <SectionHeader title={`What ${brand.name} changed // each with a notice`} count={changed.length} />
        {changed.length === 0 ? (
          <p className="type-body text-text-secondary">Nothing yet.</p>
        ) : (
          <Table label={`What ${brand.name} changed in ${projectName(p.project.folder)}`}>
            <colgroup>
              <col />
              <col className="w-64" />
              <col className="w-28" />
            </colgroup>
            <TableHeader>
              <TableRow>
                <TableHead>Change</TableHead>
                <TableHead>Rule it serves</TableHead>
                <TableHead>Notice</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {changed.map((c) => (
                <TableRow key={c.id}>
                  <TableCell>{c.changed}</TableCell>
                  <TableCell>{c.rule}</TableCell>
                  <TableCell>{noticeWords(c)}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        )}
      </section>
    </div>
  );
}

export function ProjectsTab({ project }: { project?: string }) {
  const frame = useAppFrame();
  const navigate = useNavigate();
  const q = useQuery(projectChecksQuery());
  const corrections = useQuery(correctionsQuery);
  const list = projectOrder(q.data?.projects ?? []);
  const open = list.find((p) => p.project.folder === project) ?? list[0];
  const pick = (folder: string) => void navigate({ to: "/workspace", search: (prev) => ({ ...prev, tab: "projects" as const, project: folder }), replace: true });
  return (
    <>
      <WorkspaceHead overline="Workspace // Projects" title="Projects" sub={`Each project's context: what needs you, and what ${brand.name} changed.`} waiting={false} />
      <Inset>
        <ListRead
          name="Projects"
          loadingLabel="Reading the projects"
          read={q}
          empty={!!q.data && list.length === 0}
          emptyWords={{ title: "No projects found.", body: "A folder with a README or a baton in your projects area shows here." }}
          failedTitle="Couldn't read the projects"
        >
          <div className={frame.layout === "expanded" ? "grid grid-cols-[--spacing(75)_minmax(0,1fr)] gap-10" : "flex flex-col gap-8"}>
            <section aria-label="Projects" className="flex flex-col">
              <SectionHeader title="Projects" count={list.length} />
              <ul className="flex flex-col">
                {list.map((p) => {
                  const w = projectLine(p, projectCorrections(corrections.data?.corrections ?? [], p.project.folder));
                  return (
                    <ListRow
                      key={p.project.folder}
                      render={<li />}
                      size="compact"
                      selected={open?.project.folder === p.project.folder}
                      title={projectName(p.project.folder)}
                      meta={w.line}
                      status={w.mark}
                      onClick={() => pick(p.project.folder)}
                    />
                  );
                })}
              </ul>
            </section>
            {open && <Project key={open.project.folder} p={open} />}
          </div>
        </ListRead>
      </Inset>
    </>
  );
}
