import { useQuery } from "@tanstack/react-query";
import { Badge, buttonVariants, Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle, Icon, Spinner, cn } from "@unicron/ui";
import { Link, useNavigate, useSearch } from "@tanstack/react-router";
import { useCallback, useEffect, useRef } from "react";
import { Editor, type EditorHandle } from "@/components/Editor";
import { Page, PaneBar, SampleTag } from "@/components/Page";
import { SkillSections, useSkill } from "@/components/SkillsView";
import { RunBadge } from "@/components/Status";
import { linkName, resolveLink } from "@/lib/doc";
import { filesQuery, skillsQuery, SOURCE } from "@/lib/engine";
import { remember } from "@/lib/palette";

/**
 * A skill's page (Stage 2 item 8): the document, read-only with the Library's live preview, beside
 * its contract: triggers, edges, what a trigger loads, what uses it and its check status. A link in
 * the document opens the skill's page when it names a skill, or the file in the Library.
 */
export function SkillPage() {
  const { path } = useSearch({ from: "/skill" });
  const navigate = useNavigate();
  const skills = useQuery(skillsQuery);
  const files = useQuery(filesQuery);
  const list = skills.data ?? [];
  const byName = new Map(list.map((s) => [s.name, s]));
  const skill = list.find((s) => s.path === path);
  const data = useSkill(skill);
  const editor = useRef<EditorHandle>(null);
  const entries = files.data ?? [];
  useEffect(() => {
    if (skill) remember({ kind: "skill", id: skill.path, label: skill.name });
  }, [skill]);

  const openSkill = useCallback((p: string) => navigate({ to: "/skill", search: { path: p } }), [navigate]);
  const openLink = useCallback(
    (target: string) => {
      const named = byName.get(target);
      if (named) return void openSkill(named.path);
      const p = resolveLink(target, entries);
      if (!p) return;
      const asSkill = list.find((s) => s.path === p);
      void (asSkill ? openSkill(p) : navigate({ to: "/library", search: { file: p } }));
    },
    [byName, entries, list, navigate, openSkill],
  );
  const linkNames = useCallback(
    () => entries.filter((e) => e.path.endsWith(".md")).map((e) => ({ name: linkName(e.path), detail: e.path.split("/").slice(0, -1).join("/") })),
    [entries],
  );

  const issues = data.issues.length;
  return (
    <Page place="skills">
      <PaneBar className="px-6">
        <Link to="/skills" className={cn(buttonVariants({ variant: "ghost" }))}>
          <Icon name="arrow_back" /> Domains & skills
        </Link>
        {skill && (
          <>
            <span className="min-w-0 truncate font-mono text-sm font-medium">{skill.name}</span>
            {skill.tier && <Badge variant="outline">{skill.tier}</Badge>}
            {skill.domain && <Badge variant="outline">{skill.domain}</Badge>}
          </>
        )}
        <div className="flex-1" />
        {skill && data.text && (
          <RunBadge state={issues ? "failed" : "passed"} label={issues ? `${issues} ${issues === 1 ? "issue" : "issues"}` : "Passes its checks"} />
        )}
        {skill && (
          <Link to="/library" search={{ file: skill.path }} className={cn(buttonVariants({ variant: "outline" }))}>
            <Icon name="edit_note" /> Open in Library
          </Link>
        )}
        {SOURCE === "sample" && <SampleTag />}
      </PaneBar>
      {!skill ? (
        skills.isPending ? (
          <p className="flex items-center gap-2 p-6 text-sm text-muted-foreground"><Spinner /> Reading the skills…</p>
        ) : (
          <Empty>
            <EmptyHeader>
              <EmptyMedia variant="icon"><Icon name="search_off" /></EmptyMedia>
              <EmptyTitle>No skill here</EmptyTitle>
              <EmptyDescription>Nothing in the index is a skill at {path ?? "this address"}. It may have moved.</EmptyDescription>
            </EmptyHeader>
          </Empty>
        )
      ) : (
        <div className="grid min-h-0 flex-1 grid-cols-[minmax(0,1fr)_clamp(300px,30vw,380px)]">
          <section aria-label="Document" className="flex min-h-0 min-w-0 flex-col">
            {data.file.isPending ? (
              <p className="flex items-center gap-2 p-6 text-sm text-muted-foreground"><Spinner /> Opening {skill.path}…</p>
            ) : data.text ? (
              <div className="min-h-0 flex-1">
                <Editor
                  key={skill.path}
                  ref={editor}
                  path={skill.path}
                  text={data.document}
                  ending={data.ending}
                  readOnly
                  onChange={() => {}}
                  onSave={() => {}}
                  onOpenLink={openLink}
                  linkNames={linkNames}
                />
              </div>
            ) : (
              <p className="p-6 text-sm text-muted-foreground">{data.file.data?.readonly ?? "This file can't be shown here."}</p>
            )}
          </section>
          <aside aria-label="Contract" className="min-h-0 overflow-y-auto border-l">
            <SkillSections skill={skill} byName={byName} onPick={(s) => void openSkill(s.path)} data={data} withDocument={false} />
            <p className="px-4 py-3 font-mono type-meta text-muted-foreground break-all">{skill.path}</p>
          </aside>
        </div>
      )}
    </Page>
  );
}
