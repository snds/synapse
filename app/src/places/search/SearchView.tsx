import { useQuery } from "@tanstack/react-query";
import { Link, useNavigate, useSearch } from "@tanstack/react-router";
import { EmptyState, Highlight, ListRow, SearchField, SectionHeader, Skeleton } from "@unicron/ui";
import { useEffect, useState } from "react";
import { Page, SampleTag } from "@/components/Page";
import { SOURCE, filesQuery, projectsQuery, skillsQuery } from "@/lib/engine";
import { counted } from "@/lib/remedy";
import { lead } from "@/lib/rich";
import { says } from "@/lib/resume";
import { SETTINGS_SECTIONS, type SettingsSection } from "@/lib/settings";
import { KIND_LABEL, results, total, type Result } from "@/places/search/results";

/** The link a result opens: the item, in its own place. */
function ResultLink({ result, ...props }: { result: Result } & Omit<React.ComponentProps<"a">, "href">) {
  if (result.kind === "knowledge") return <Link to="/library" search={{ file: result.id }} {...props} />;
  if (result.kind === "skills") return <Link to="/skills" search={{ skill: result.id }} {...props} />;
  if (result.kind === "projects") return <Link to="/projects" search={{ project: result.id }} {...props} />;
  return <Link to="/settings" search={{ section: result.id === "profile" ? undefined : (result.id as SettingsSection) }} {...props} />;
}

/**
 * Search: finds a thing by its words. The words live in the address (`q`), so a search can be
 * linked and comes back on a reload. One ranking, the command menu's own, over the workspace's
 * skills, files and projects and Settings' sections; each row opens its item in its own place.
 */
export function SearchView() {
  const { q = "", kind } = useSearch({ from: "/search" });
  const navigate = useNavigate({ from: "/search" });
  // The field keeps what's typed; the address follows it, without a history entry per letter.
  const [words, setWords] = useState(q);
  useEffect(() => setWords(q), [q]);
  const type = (next: string) => {
    setWords(next);
    void navigate({ search: (prev) => ({ ...prev, q: next || undefined }), replace: true });
  };
  const asked = q.trim().length > 0;
  const skills = useQuery({ ...skillsQuery, enabled: asked });
  const files = useQuery({ ...filesQuery, enabled: asked });
  const projects = useQuery({ ...projectsQuery, enabled: asked });
  const groups = results(q, {
    skills: skills.data,
    files: files.data,
    projects: projects.data?.map((p) => ({ path: p.path, title: p.title, next: says(p.fields.next_action) ? lead(p.fields.next_action, 120).lead : undefined })),
    settings: SETTINGS_SECTIONS.flatMap((g) => g.items.map((i) => ({ id: i.id, label: i.label, group: g.group, keywords: i.keywords }))),
  }, kind);
  const reading = asked && (skills.isPending || files.isPending || projects.isPending);
  const count = total(groups);
  return (
    <Page place="search">
      <div className="mx-auto flex w-full max-w-4xl flex-col gap-6 p-6 pb-16">
        <div className="flex flex-wrap items-end gap-4">
          {/* The field keeps a usable width: where there's too little, the tag goes under it. */}
          <div className="min-w-0 grow basis-64">
            <SearchField label="Search skills, files, projects and settings" value={words} onValueChange={type} autoFocus />
          </div>
          {/* Beside the field itself, not its label: as tall as the field, and centred on it. */}
          {SOURCE === "sample" && <div className="flex h-12 items-center"><SampleTag /></div>}
        </div>
        <p role="status" className="sr-only">{asked && !reading ? counted(count, "result") : ""}</p>
        {groups.map((g) => (
          <section key={g.kind} className="flex flex-col">
            <SectionHeader title={KIND_LABEL[g.kind]} count={g.results.length} />
            <ul className="flex flex-col">
              {g.results.map((r) => (
                <ListRow
                  key={r.id}
                  render={<li />}
                  size="compact"
                  title={<Highlight text={r.title} query={q} />}
                  meta={r.meta}
                  metaStyle={r.kind === "projects" ? "plain" : "label"}
                  mainRender={<ResultLink result={r} />}
                />
              ))}
            </ul>
          </section>
        ))}
        {reading && (
          <div className="flex flex-col gap-2" aria-hidden>
            {[0, 1, 2].map((i) => <Skeleton key={i} variant="row" />)}
          </div>
        )}
        {asked && !reading && count === 0 && <EmptyState overline="Search // 00" title="Nothing matches." body="Try fewer words, or another kind." />}
      </div>
    </Page>
  );
}
