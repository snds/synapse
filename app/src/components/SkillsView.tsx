import { useQuery } from "@tanstack/react-query";
import { CopyBlock } from "@/components/CopyBlock";
import { Badge, buttonVariants, Icon, type IconName, Spinner, cn, formatNavCount } from "@unicron/ui";
import { Link, useNavigate, useSearch } from "@tanstack/react-router";
import { useEffect, useId, useState } from "react";
import { DetailSheet, Fact, MoreList, SheetSection } from "@/components/DetailSheet";
import { FileLink } from "@/shared/format";
import { Page, SampleTag } from "@/components/Page";
import { SeverityBadge } from "@/components/Status";
import { backlinksQuery, fileQuery, simulateQuery, skillsQuery, SOURCE, type Skill } from "@/lib/engine";
import { remember } from "@/lib/palette";
import { counted } from "@/lib/remedy";
import { lead, plain } from "@/lib/rich";
import { domainTree, makeup, type DomainTree } from "@/lib/skills";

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
      <button type="button" className="font-mono text-xs text-primary-text underline-offset-2 hover:underline focus-visible:underline outline-none" onClick={() => onPick(s)}>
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
            <CopyBlock text={data.document} className="max-h-[60vh] border bg-accent/40 leading-5 break-words" />
          ) : (
            <p className="text-sm text-muted-foreground">{file.data?.readonly ?? "Reading…"}</p>
          )}
          <p className="font-mono type-meta text-muted-foreground break-all">{skill.path}</p>
        </SheetSection>
      )}
    </>
  );
}

/** A skill's sheet (F1, F2): the contract first, the rest a click away, and its page for reading. */
export function SkillDetails({ skill, byName, onPick, onClose }: {
  skill?: Skill;
  byName: Map<string, Skill>;
  onPick: (s: Skill) => void;
  onClose: () => void;
}) {
  const data = useSkill(skill);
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
            <Link to="/skill" search={{ path: skill.path }} className={cn(buttonVariants({ variant: "outline" }))}>
              <Icon name="document" /> Open the page
            </Link>
            <Link to="/library" search={{ file: skill.path }} className={cn(buttonVariants({ variant: "ghost" }))}>
              <Icon name="edit" /> Open in Knowledge
            </Link>
          </>
        )
      }
    >
      {skill && <SkillSections skill={skill} byName={byName} onPick={onPick} data={data} withDocument />}
    </DetailSheet>
  );
}

/** One skill as a row: its name and the lead of its description; nested ones are indented. */
function SkillRow({ s, selected, onSelect, nested, icon, note, strong }: {
  s: Skill;
  selected?: string;
  onSelect: (s: Skill) => void;
  nested?: boolean;
  icon?: IconName;
  /** A hub's name, a step up from its spokes'. */
  strong?: boolean;
  /** A short note after the name, such as the domain a spoke comes from. */
  note?: string;
}) {
  return (
    <button
      type="button"
      aria-current={selected === s.path ? "true" : undefined}
      onClick={() => onSelect(s)}
      className={cn(
        // Nested rows indent the name only, so every description starts on the same line.
        "grid w-full grid-cols-[1.25rem_minmax(0,16rem)_minmax(0,1fr)] items-center gap-3 py-2 pr-4 pl-4 text-left outline-none focus-visible:bg-accent",
        selected === s.path ? "bg-primary-soft text-foreground edge-l" : "hover:bg-state-hover",
      )}
    >
      <span className="flex text-muted-foreground">{icon && <Icon name={icon} />}</span>
      <span className={cn("flex min-w-0 items-baseline gap-2", nested && "pl-5")}>
        <span className={cn("truncate font-mono", strong ? "type-body-strong" : "type-body")}>{s.name}</span>
        {note && <span className="type-meta shrink-0 text-muted-foreground">{note}</span>}
      </span>
      <span className="type-support truncate">{plain(lead(s.description, 160).lead)}</span>
    </button>
  );
}

/**
 * A group that opens to its skills: a hub and its spokes, or the cross-cutting and other skills. A
 * hub's row opens its sheet like any skill's; the count beside it opens its spokes (a separate
 * button, so neither is nested in the other).
 */
function SkillGroup({ head, icon, title, count, skills, selected, onSelect, domain }: {
  head?: Skill;
  icon: IconName;
  title: string;
  count: string;
  skills: Skill[];
  selected?: string;
  onSelect: (s: Skill) => void;
  domain: string;
}) {
  const [open, setOpen] = useState(() => skills.some((s) => s.path === selected));
  const id = useId();
  const chevron = <span className={cn("flex text-muted-foreground transition-transform motion-reduce:transition-none", open && "rotate-90")}><Icon name="chevron--right" /></span>;
  return (
    <>
      {head ? (
        <div className="grid grid-cols-[minmax(0,1fr)_auto] items-stretch">
          <SkillRow s={head} selected={selected} onSelect={onSelect} icon={icon} strong />
          <button
            type="button"
            aria-expanded={open}
            aria-controls={id}
            aria-label={`${open ? "Hide" : "Show"} ${head.name}'s ${count}`}
            onClick={() => setOpen(!open)}
            className="type-meta flex items-center gap-2 pr-4 pl-3 text-muted-foreground tabular-nums outline-none hover:bg-state-hover focus-visible:bg-accent"
          >
            {count} {chevron}
          </button>
        </div>
      ) : (
        <button
          type="button"
          aria-expanded={open}
          aria-controls={id}
          onClick={() => setOpen(!open)}
          className="grid w-full grid-cols-[1.25rem_minmax(0,1fr)_auto] items-center gap-3 py-2 pr-4 pl-4 text-left outline-none hover:bg-state-hover focus-visible:bg-accent"
        >
          <span className="flex text-muted-foreground"><Icon name={icon} /></span>
          <span className="type-body-strong truncate">{title}</span>
          <span className="type-meta flex items-center gap-2 text-muted-foreground tabular-nums">{count} {chevron}</span>
        </button>
      )}
      {open && (
        <ul id={id} className="divide-y border-t bg-accent/20" aria-label={head ? `${head.name}'s spokes` : title}>
          {skills.map((s) => (
            <li key={s.path}>
              <SkillRow s={s} selected={selected} onSelect={onSelect} nested note={s.domain && s.domain !== domain ? `from ${s.domain}` : undefined} />
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

/**
 * One domain (F23): its foundations first and set apart, since they load before anything else in
 * it; then each hub, which opens to its spokes; then the cross-cutting and other skills, each a
 * group of their own.
 */
function Domain({ t, selected, onSelect }: { t: DomainTree; selected?: string; onSelect: (s: Skill) => void }) {
  const id = `domain-${t.domain.replaceAll(/\W+/g, "-")}`;
  return (
    <section aria-labelledby={id} className="flex flex-col gap-2">
      <div className="flex flex-wrap items-baseline gap-x-3 gap-y-0.5">
        <h2 id={id} className="type-section-title">{t.domain[0].toUpperCase() + t.domain.slice(1)}</h2>
        <p className="type-meta text-muted-foreground">{makeup(t)}</p>
      </div>
      <div className="overflow-hidden rounded-lg border bg-card">
        {t.foundations.length > 0 && (
          // An inset edge, not a border, so the band's icons line up with the rows below it.
          <div className="border-b bg-brand-surface/40 shadow-[inset_2px_0_0_var(--color-brand-text)]">
            <p className="type-overline px-4 pt-2.5 pb-1 text-brand-text">Foundations · load first</p>
            <ul className="divide-y divide-brand-text/10" aria-label={`${t.domain} foundations`}>
              {t.foundations.map((s) => (
                <li key={s.path}>
                  <SkillRow s={s} selected={selected} onSelect={onSelect} icon="layers" />
                </li>
              ))}
            </ul>
          </div>
        )}
        <ul className="divide-y" aria-label={`${t.domain} skills`}>
          {t.hubs.map((h) => (
            <li key={h.hub.path}>
              {h.spokes.length ? (
                <SkillGroup head={h.hub} icon="chart--relationship" title={h.hub.name} count={counted(h.spokes.length, "spoke")} skills={h.spokes} selected={selected} onSelect={onSelect} domain={t.domain} />
              ) : (
                <SkillRow s={h.hub} selected={selected} onSelect={onSelect} icon="chart--relationship" />
              )}
            </li>
          ))}
          {t.crossCutting.length > 0 && (
            <li>
              <SkillGroup icon="filter" title="Cross-cutting" count={formatNavCount(t.crossCutting.length)} skills={t.crossCutting} selected={selected} onSelect={onSelect} domain={t.domain} />
            </li>
          )}
          {t.other.length > 0 && (
            <li>
              <SkillGroup icon="overflow-menu--horizontal" title={t.hubs.length || t.crossCutting.length ? "Other skills" : "Skills"} count={formatNavCount(t.other.length)} skills={t.other} selected={selected} onSelect={onSelect} domain={t.domain} />
            </li>
          )}
        </ul>
      </div>
    </section>
  );
}

/** Domains & skills: every skill by domain, as its structure (F23). */
export function SkillsView() {
  const { skill } = useSearch({ from: "/skills" });
  const navigate = useNavigate({ from: "/skills" });
  const skills = useQuery(skillsQuery);
  const list = skills.data ?? [];
  const selected = list.find((s) => s.path === skill);
  const byName = new Map(list.map((s) => [s.name, s]));
  useEffect(() => {
    if (selected) remember({ kind: "skill", id: selected.path, label: selected.name });
  }, [selected]);
  const tree = domainTree(list);
  const pick = (s: Skill) => navigate({ search: (prev) => ({ ...prev, skill: s.path }), replace: true });
  return (
    <Page place="skills">
      <SkillDetails
        skill={selected}
        byName={byName}
        onPick={pick}
        onClose={() => navigate({ search: (prev) => ({ ...prev, skill: undefined }), replace: true })}
      />
      <div className="flex items-center gap-2 px-6 pt-4">
        <p className="type-support">
          {counted(list.length, "skill")} in {counted(tree.length, "domain")}. Foundations load first; a hub opens to its spokes.
        </p>
        <div className="flex-1" />
        {SOURCE === "sample" && <SampleTag />}
      </div>
      <div className="flex flex-col gap-6 p-6">
        {tree.map((t) => (
          <Domain key={t.domain} t={t} selected={selected?.path} onSelect={pick} />
        ))}
      </div>
    </Page>
  );
}
