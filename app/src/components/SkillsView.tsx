import { useQuery } from "@tanstack/react-query";
import { Badge, Button, buttonVariants, Icon, Input, Spinner, cn } from "@unicron/ui";
import { Link, useNavigate, useSearch } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import { DetailSheet, Fact, MoreList, SheetSection } from "@/components/DetailSheet";
import { FileLink } from "@/components/Inspector";
import { Page, SampleTag } from "@/components/Page";
import { SeverityBadge } from "@/components/Status";
import { backlinksQuery, fileQuery, simulateQuery, skillsQuery, SOURCE, type Skill } from "@/lib/engine";
import { remember } from "@/lib/palette";

/** Tiers in loading order: foundations first (AGENTS.md's precedence). */
const TIER_ORDER = ["foundation", "hub", "spoke", "cross-cutting"];
const tierRank = (t: string | null) => (t ? (TIER_ORDER.indexOf(t) + 1 || 9) : 10);

/** Frontmatter values as a list of names, whatever form they take (a list, or one string). */
function names(v: unknown): string[] {
  if (Array.isArray(v)) return v.map(String).filter(Boolean);
  if (typeof v === "string" && v.trim()) return v.split(",").map((s) => s.trim()).filter(Boolean);
  return [];
}

/** A file's text without its frontmatter. */
function body(text: string): string {
  const m = /^---\r?\n[\s\S]*?\r?\n---\r?\n?/.exec(text);
  return (m ? text.slice(m[0].length) : text).trim();
}

/** What a skill's sheet and page read: its file, what links to it, and what its first trigger loads. */
export function useSkill(skill?: Skill) {
  const file = useQuery({ ...fileQuery(skill?.path ?? ""), enabled: !!skill });
  const links = useQuery({ ...backlinksQuery(skill?.path ?? ""), enabled: !!skill });
  const fm = file.data?.node?.frontmatter ?? {};
  const meta = (fm.metadata && typeof fm.metadata === "object" ? fm.metadata : {}) as Record<string, unknown>;
  const pick = (k: string) => names(fm[k] ?? meta[k]);
  const triggers = pick("triggers");
  const first = triggers[0] ?? "";
  const sim = useQuery({ ...simulateQuery(first), enabled: !!skill && !!first });
  const usedBy = [...new Set((links.data ?? []).map((l) => l.source))];
  const issues = file.data?.issues ?? [];
  const text = file.data?.file?.text ?? "";
  const ending = file.data?.file?.ending ?? "\n";
  return { file, links, pick, triggers, first, sim, usedBy, issues, text, ending, document: body(text) };
}

/**
 * A skill's contract and edges (F2), for its sheet and its page (item 8): what fires it, what it
 * needs, what governs it, what a trigger loads, what uses it and its checks. The sheet adds the
 * document as a last section; the page shows it beside these.
 */
export function SkillSections({ skill, byName, onPick, data, withDocument }: {
  skill: Skill;
  byName: Map<string, Skill>;
  onPick: (s: Skill) => void;
  data: ReturnType<typeof useSkill>;
  withDocument: boolean;
}) {
  const { file, links, pick, triggers, first, sim, usedBy, issues, text } = data;
  const SkillRef = ({ name }: { name: string }) => {
    const s = byName.get(name);
    return s ? (
      <button type="button" className="font-mono text-xs text-primary underline-offset-2 hover:underline focus-visible:underline outline-none" onClick={() => onPick(s)}>
        {name}
      </button>
    ) : (
      <span className="font-mono text-xs text-muted-foreground" title="No skill by this name">{name}</span>
    );
  };
  const refs = (list: string[]) =>
    list.length ? <span className="flex flex-wrap gap-x-3 gap-y-1">{list.map((n) => <SkillRef key={n} name={n} />)}</span> : <span className="text-muted-foreground">None</span>;
  return (
    <>
      <SheetSection title="What it's for" defaultOpen>
        <p className="text-sm whitespace-pre-wrap">{skill.description || "No description."}</p>
      </SheetSection>
      <SheetSection title="Contract" defaultOpen>
        {file.isPending ? (
          <p className="flex items-center gap-2 text-sm text-muted-foreground"><Spinner /> Reading the skill…</p>
        ) : (
          <dl className="flex flex-col gap-4">
            <Fact label={`Triggers (${triggers.length})`}>
              {triggers.length ? (
                <span className="flex flex-wrap gap-1.5">{triggers.map((tr) => <Badge key={tr} variant="secondary">{tr}</Badge>)}</span>
              ) : (
                <span className="text-muted-foreground">None: it loads only as another skill's prerequisite or hub</span>
              )}
            </Fact>
            <Fact label="Hub">{refs(skill.hub ? [skill.hub] : [])}</Fact>
            <Fact label="Needs first (prerequisites)">{refs(pick("prerequisites"))}</Fact>
            <Fact label="Governed by (lenses after the work)">{refs(pick("governed_by"))}</Fact>
            <Fact label="Related">{refs(pick("related"))}</Fact>
            {pick("defers_to").length > 0 && <Fact label="Defers to">{refs(pick("defers_to"))}</Fact>}
            {pick("surfaces").length > 0 && <Fact label="Surfaces">{pick("surfaces").join(", ")}</Fact>}
          </dl>
        )}
      </SheetSection>
      {first && (
        <SheetSection title={`What “${first}” loads`} count={sim.data?.files.length}>
          {sim.isPending ? (
            <p className="flex items-center gap-2 text-sm text-muted-foreground"><Spinner /> Routing…</p>
          ) : sim.isError ? (
            <p className="text-sm text-danger-text">{String(sim.error)}</p>
          ) : (
            <>
              <ol className="flex flex-col gap-1">
                {sim.data.files.map((f, i) => (
                  <li key={f.path} className="flex items-baseline gap-2 text-xs">
                    <span className="w-4 text-muted-foreground tabular-nums">{i + 1}</span>
                    <span className="flex-1 font-mono break-all">{sim.data.route.load_set.load[i] ?? f.path}</span>
                    <span className="text-muted-foreground tabular-nums">{f.tokens.toLocaleString()}</span>
                  </li>
                ))}
              </ol>
              <p className="text-xs text-muted-foreground">
                <span className="tabular-nums">{sim.data.tokens.toLocaleString()}</span> tokens in all (estimate)
              </p>
            </>
          )}
        </SheetSection>
      )}
      <SheetSection title="Used by" count={links.data ? usedBy.length : undefined}>
        <MoreList items={usedBy} render={(s) => <FileLink path={s} />} empty={<p className="text-sm text-muted-foreground">Nothing links here.</p>} />
      </SheetSection>
      <SheetSection title="Checks" count={issues.length} defaultOpen={issues.length > 0}>
        {issues.length ? (
          <ul className="flex flex-col gap-2">
            {issues.map((i, n) => (
              <li key={n} className="flex flex-col gap-1">
                <SeverityBadge severity={i.severity} className="self-start" />
                <span className="text-sm">{i.summary}</span>
              </li>
            ))}
          </ul>
        ) : (
          <p className="text-sm text-muted-foreground">No issues.</p>
        )}
      </SheetSection>
      {withDocument && (
        <SheetSection title="Document">
          {text ? (
            <pre className="max-h-[60vh] overflow-auto rounded-md border bg-muted/40 p-3 font-mono text-xs leading-5 whitespace-pre-wrap break-words">{data.document}</pre>
          ) : (
            <p className="text-sm text-muted-foreground">{file.data?.readonly ?? "Reading…"}</p>
          )}
          <p className="font-mono text-[11px] text-muted-foreground break-all">{skill.path}</p>
        </SheetSection>
      )}
    </>
  );
}

/** A skill's sheet (F1, F2): the contract first, the rest a click away, and its page for reading. */
function SkillDetails({ skill, byName, onPick, onSimulate, onClose }: {
  skill?: Skill;
  byName: Map<string, Skill>;
  onPick: (s: Skill) => void;
  onSimulate: (request: string) => void;
  onClose: () => void;
}) {
  const data = useSkill(skill);
  const first = data.first;
  return (
    <DetailSheet
      open={!!skill}
      onClose={onClose}
      kind="Skill"
      webPath={skill?.path}
      title={skill && <span className="font-mono">{skill.name}</span>}
      badge={
        skill && (
          <span className="flex flex-wrap gap-1.5">
            {skill.tier && <Badge variant="outline">{skill.tier}</Badge>}
            {skill.domain && <Badge variant="outline">{skill.domain}</Badge>}
          </span>
        )
      }
      actions={
        skill && (
          <>
            <Link to="/skill" search={{ path: skill.path }} className={buttonVariants({ variant: "outline" })}>
              <Icon name="article" /> Open the page
            </Link>
            <Link to="/library" search={{ file: skill.path }} className={buttonVariants({ variant: "ghost" })}>
              <Icon name="edit_note" /> Open in Library
            </Link>
            {first && (
              <Button variant="ghost" onClick={() => onSimulate(first)}>
                <Icon name="play_arrow" /> Simulate “{first.length > 24 ? first.slice(0, 24) + "…" : first}”
              </Button>
            )}
          </>
        )
      }
    >
      {skill && <SkillSections skill={skill} byName={byName} onPick={onPick} data={data} withDocument />}
    </DetailSheet>
  );
}

/** "What will this request load?" (journey 5): the router behind `sy route`, with token costs. */
function Simulator({ request, onRequest }: { request: string; onRequest: (r: string) => void }) {
  const [text, setText] = useState(request);
  useEffect(() => setText(request), [request]);
  const sim = useQuery({ ...simulateQuery(request), enabled: request.trim().length > 0 });
  return (
    <section className="flex flex-col gap-3 border-b px-6 py-4" aria-label="Load simulator">
      <form
        className="flex items-center gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          onRequest(text.trim());
        }}
      >
        <Input
          value={text}
          onChange={(e) => setText(e.target.value)}
          placeholder="Type a request to see what it loads, such as “dark-mode palette for this dashboard”"
          aria-label="Request"
        />
      </form>
      {request && (sim.isPending ? (
        <p className="flex items-center gap-2 text-sm text-muted-foreground"><Spinner /> Routing…</p>
      ) : sim.isError ? (
        <p className="text-sm text-danger-text">{String(sim.error)}</p>
      ) : sim.data.files.length === 0 ? (
        <p className="text-sm text-muted-foreground">This request loads no skills.</p>
      ) : (
        <div className="flex flex-col gap-2">
          <p className="text-xs text-muted-foreground">
            Loads <span className="tabular-nums">{sim.data.files.length}</span> skills, foundations first ·{" "}
            <span className="tabular-nums">{sim.data.tokens.toLocaleString()}</span> tokens (estimate, {sim.data.estimator})
          </p>
          <ol className="divide-y rounded-lg border bg-card">
            {sim.data.files.map((f, i) => (
              <li key={f.path} className="flex items-center gap-3 px-4 py-2">
                <span className="w-5 text-xs text-muted-foreground tabular-nums">{i + 1}</span>
                <span className="flex-1 truncate font-mono text-sm">{sim.data.route.load_set.load[i] ?? f.path}</span>
                <span className="text-xs text-muted-foreground tabular-nums">{f.tokens.toLocaleString()} tokens</span>
              </li>
            ))}
          </ol>
          <p className="text-xs text-muted-foreground">
            Suggestions: {sim.data.route.load_set.suggest.join(", ") || "none"} · After the work: {sim.data.route.load_set.lenses.join(", ") || "no lenses"}
          </p>
        </div>
      ))}
    </section>
  );
}

/** Domains & skills: every skill, grouped by domain, foundations first, and the load simulator. */
export function SkillsView() {
  const { skill, q } = useSearch({ from: "/skills" });
  const navigate = useNavigate({ from: "/skills" });
  const skills = useQuery(skillsQuery);
  const list = skills.data ?? [];
  const selected = list.find((s) => s.path === skill);
  const byName = new Map(list.map((s) => [s.name, s]));
  useEffect(() => {
    if (selected) remember({ kind: "skill", id: selected.path, label: selected.name });
  }, [selected]);
  const groups = new Map<string, Skill[]>();
  for (const s of list) {
    const d = s.domain ?? "No domain";
    groups.set(d, [...(groups.get(d) ?? []), s]);
  }
  const domains = [...groups.keys()].sort((a, b) => (a === "No domain" ? 1 : b === "No domain" ? -1 : a.localeCompare(b)));
  return (
    <Page place="skills">
      <SkillDetails
        skill={selected}
        byName={byName}
        onPick={(s) => navigate({ search: (prev) => ({ ...prev, skill: s.path }), replace: true })}
        onSimulate={(r) => navigate({ search: (prev) => ({ ...prev, q: r }), replace: true })}
        onClose={() => navigate({ search: (prev) => ({ ...prev, skill: undefined }), replace: true })}
      />
      <Simulator request={q ?? ""} onRequest={(r) => navigate({ search: (prev) => ({ ...prev, q: r || undefined }), replace: true })} />
      <div className="flex items-center gap-2 px-6 pt-3 text-xs text-muted-foreground">
        <span className="tabular-nums">{list.length}</span> skills in <span className="tabular-nums">{domains.length}</span> domains
        <div className="flex-1" />
        {SOURCE === "sample" && <SampleTag />}
      </div>
      <div className="flex flex-col gap-5 p-6">
        {domains.map((d) => (
          <section key={d} aria-label={d}>
            <h2 className="pb-1.5 text-[13px] font-semibold capitalize">{d}</h2>
            <ul className="divide-y rounded-lg border bg-card" aria-label={`${d} skills`}>
              {[...(groups.get(d) ?? [])]
                .sort((a, b) => tierRank(a.tier) - tierRank(b.tier) || a.name.localeCompare(b.name))
                .map((s) => (
                  <li key={s.path}>
                    <button
                      type="button"
                      aria-current={selected?.path === s.path ? "true" : undefined}
                      onClick={() => navigate({ search: (prev) => ({ ...prev, skill: s.path }), replace: true })}
                      className={cn(
                        "grid w-full grid-cols-[220px_1fr_auto] items-center gap-3 px-4 py-2 text-left outline-none focus-visible:bg-accent",
                        selected?.path === s.path ? "bg-accent text-accent-foreground" : "hover:bg-muted/60",
                      )}
                    >
                      <span className="truncate font-mono text-sm">{s.name}</span>
                      <span className="truncate text-xs text-muted-foreground">{s.description}</span>
                      {s.tier ? <Badge variant="outline">{s.tier}</Badge> : <span />}
                    </button>
                  </li>
                ))}
            </ul>
          </section>
        ))}
      </div>
    </Page>
  );
}
