import { useQuery } from "@tanstack/react-query";
import { Link, useNavigate, useRouter, useSearch } from "@tanstack/react-router";
import { EmptyState, FilterChip, FilterChipGroup, Highlight, ListRow, SearchField, SectionHeader, Skeleton } from "@unicron/ui";
import { useEffect, useState } from "react";
import { Page, SampleTag } from "@/components/Page";
import { SOURCE, filesQuery, overviewQuery, projectsQuery, skillsQuery } from "@/lib/engine";
import { harnessesQuery } from "@/lib/harnesses";
import { recents } from "@/lib/palette";
import { counted, forYou } from "@/lib/remedy";
import { SeverityMark } from "@/shared/severity";
import { KINDS, type Kind } from "@/places/search/route";
import { lead } from "@/lib/rich";
import { says } from "@/lib/resume";
import { SETTINGS_SECTIONS, type SettingsSection } from "@/lib/settings";
import { KIND_LABEL, kindCounts, results, total, type Result } from "@/places/search/results";

/** The link a result opens: the item, in its own place. */
function ResultLink({ result, ...props }: { result: Result } & Omit<React.ComponentProps<"a">, "href">) {
  if (result.kind === "knowledge") return <Link to="/library" search={{ file: result.id }} {...props} />;
  if (result.kind === "skills") return <Link to="/skills" search={{ skill: result.id }} {...props} />;
  if (result.kind === "projects") return <Link to="/projects" search={{ project: result.id }} {...props} />;
  // An issue opens in its check's row, ringed (Y-07).
  if (result.kind === "checks") return <Link to="/health" search={{ check: result.parent, issue: result.id }} {...props} />;
  if (result.kind === "harnesses" && result.review) return <Link to="/harnesses" search={{ tab: "review", proposal: result.id }} {...props} />;
  if (result.kind === "harnesses") return <Link to="/harnesses" search={{ harness: result.id }} {...props} />;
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
  const router = useRouter();
  // The field keeps what's typed; the address follows it, without a history entry per letter.
  const [words, setWords] = useState(q);
  useEffect(() => setWords(q), [q]);
  const type = (next: string) => {
    setWords(next);
    void navigate({ search: (prev) => ({ ...prev, q: next || undefined }), replace: true });
  };
  const choose = (next: string) => void navigate({ search: (prev) => ({ ...prev, kind: next === "all" ? undefined : (next as Kind) }), replace: true });
  // Esc clears the field (the field's own); a second Esc leaves for where Search was opened from.
  const leave = () => (router.history.canGoBack() ? router.history.back() : void navigate({ to: "/" }));
  const asked = q.trim().length > 0;
  const skills = useQuery({ ...skillsQuery, enabled: asked });
  const files = useQuery({ ...filesQuery, enabled: asked });
  const projects = useQuery({ ...projectsQuery, enabled: asked });
  const overview = useQuery({ ...overviewQuery, enabled: asked });
  const harnesses = useQuery({ ...harnessesQuery, enabled: asked });
  const sources = {
    skills: skills.data,
    files: files.data,
    projects: projects.data?.map((p) => ({ path: p.path, title: p.title, next: says(p.fields.next_action) ? lead(p.fields.next_action, 120).lead : undefined })),
    settings: SETTINGS_SECTIONS.flatMap((g) => g.items.map((i) => ({ id: i.id, label: i.label, group: g.group, keywords: i.keywords }))),
    checks: overview.data ? forYou(overview.data.issues, overview.data) : undefined,
    harnesses: harnesses.data?.harnesses,
    proposals: harnesses.data?.proposals,
  };
  // The chips count every kind; the list shows the one chosen.
  const every = results(q, sources);
  const counts = kindCounts(every);
  const groups = kind ? every.filter((g) => g.kind === kind) : every;
  const reading = asked && [skills, files, projects, overview, harnesses].some((r) => r.isPending);
  const count = total(groups);
  const all = total(every);
  const lately = asked ? [] : recents().slice(0, 5);
  return (
    <Page place="search">
      <div className="flex w-full max-w-3xl flex-col gap-6 pb-16" onKeyDown={(e) => { if (e.key === "Escape" && !e.defaultPrevented) { e.preventDefault(); leave(); } }}>
        <div className="flex flex-wrap items-end gap-4">
          {/* The field keeps a usable width: where there's too little, the tag goes under it. */}
          <div className="min-w-0 grow basis-64">
            <SearchField label="Search skills, knowledge, checks, harnesses, projects" value={words} onValueChange={type} autoFocus />
          </div>
          {/* Beside the field itself, not its label: as tall as the field, and centred on it. */}
          {SOURCE === "sample" && <div className="flex h-12 items-center"><SampleTag /></div>}
        </div>
        {/* All, then a chip per kind: with a count once there are words, only the kinds found. */}
        <FilterChipGroup label="Kind" scroll value={kind ?? "all"} onValueChange={choose}>
          <FilterChip value="all" count={asked && !reading ? all : undefined}>All</FilterChip>
          {KINDS.filter((k) => !asked || counts[k] || k === kind).map((k) => (
            <FilterChip key={k} value={k} count={asked && !reading ? counts[k] ?? 0 : undefined}>{KIND_LABEL[k]}</FilterChip>
          ))}
        </FilterChipGroup>
        <p role="status" className="sr-only">{asked && !reading ? counted(count, "result") : ""}</p>
        {lately.length > 0 && (
          <section className="flex flex-col">
            <SectionHeader title="Opened lately" />
            <ul className="flex flex-col">
              {lately.map((r) => (
                <ListRow
                  key={`${r.kind}:${r.id}`}
                  render={<li />}
                  size="compact"
                  title={r.label}
                  meta={r.kind === "file" ? r.id : r.kind === "skill" ? "Skill" : "Project"}
                  metaStyle="label"
                  mainRender={
                    r.kind === "file" ? <Link to="/library" search={{ file: r.id }} />
                    : r.kind === "skill" ? <Link to="/skills" search={{ skill: r.id }} />
                    : <Link to="/projects" search={{ project: r.id }} />
                  }
                />
              ))}
            </ul>
          </section>
        )}
        {groups.map((g) => (
          <section key={g.kind} className="flex flex-col">
            <SectionHeader title={KIND_LABEL[g.kind]} count={g.results.length} />
            <ul className="flex flex-col">
              {g.results.map((r) => (
                <ListRow
                  key={r.id}
                  render={<li />}
                  size="compact"
                  leading={r.severity ? <SeverityMark severity={r.severity as never} /> : undefined}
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
        {asked && !reading && count === 0 && (
          <EmptyState overline="Search // 000" title="Nothing matches." body={kind && all > 0 ? `Nothing in ${KIND_LABEL[kind]}. Pick All to see the ${counted(all, "result")}.` : "Try fewer words."} />
        )}
      </div>
    </Page>
  );
}
