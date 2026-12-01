// Skills (drawn: Mobile / 05 `42:693`, Mobile / 06 `42:961`, Desktop / 04 `43:1679`). Chips by
// tier, one flat list, and the skill beside it (pushed on a phone and at medium width): its hub,
// triggers, checks and load chain as Field Rows and rows, then the rest of its contract. Honest
// values only (app spec gap 5): no use counts and no "edited" day, which the engine doesn't give.
// The domain tree it replaces stays one step away: every skill still has its domain in its detail.
import { useQuery } from "@tanstack/react-query";
import { useNavigate, useSearch } from "@tanstack/react-router";
import { AppFrameInset, FieldRow, FieldRowAction, FieldRowValue, FilterChip, FilterChipGroup, IconTile, ListRow, SectionHeader, useAppFrame } from "@unicron/ui";
import { useEffect, useMemo } from "react";
import { useSkill } from "@/components/SkillsView";
import { overviewQuery, skillsQuery, type Skill } from "@/lib/engine";
import { remember } from "@/lib/palette";
import { counted, forYou } from "@/lib/remedy";
import { hrefTo } from "@/shell/nav";
import { DetailColumn, ListDetail, NothingChosen, useBlockInHead } from "@/shared/list-detail";
import { PlaceHead } from "@/shared/PlaceHead";
import { ListRead } from "@/shared/list-states";
import { count3 } from "@/places/checks/model";

/** The chips: all, each tier the workspace has, and the skills a check fails on. */
type Chip = "all" | "foundation" | "hub" | "spoke" | "cross-cutting" | "failing";
const CHIP_WORD: Record<Chip, string> = { all: "All", foundation: "Foundations", hub: "Hubs", spoke: "Spokes", "cross-cutting": "Cross-cutting", failing: "Failing" };
const TIERS: Chip[] = ["foundation", "hub", "spoke", "cross-cutting"];

/** A skill's load chain (contract: foundation → hub → spoke): its hubs up to the top, then itself. */
/** Skills by their domain, in the order each first appears; a skill with none under "Other". */
function byDomain(list: Skill[]): [string, Skill[]][] {
  const groups = new Map<string, Skill[]>();
  for (const s of list) {
    const d = s.domain ? s.domain[0].toUpperCase() + s.domain.slice(1) : "Other";
    groups.set(d, [...(groups.get(d) ?? []), s]);
  }
  return [...groups];
}

export function loadChain(skill: Skill, byName: Map<string, Skill>): Skill[] {
  const chain: Skill[] = [skill];
  const seen = new Set([skill.name]);
  let at = skill.hub ? byName.get(skill.hub) : undefined;
  while (at && !seen.has(at.name)) {
    chain.unshift(at);
    seen.add(at.name);
    at = at.hub ? byName.get(at.hub) : undefined;
  }
  return chain;
}

export function SkillsPlace() {
  const { skill, show } = useSearch({ from: "/skills" });
  const navigate = useNavigate({ from: "/skills" });
  const frame = useAppFrame();
  const skills = useQuery(skillsQuery);
  const overview = useQuery(overviewQuery);
  const list = useMemo(() => skills.data ?? [], [skills.data]);
  const byName = useMemo(() => new Map(list.map((s) => [s.name, s])), [list]);
  // The skills a check that is yours fails on, by the files its issues name.
  const issuesBy = useMemo(() => {
    const by = new Map<string, number>();
    for (const i of overview.data ? forYou(overview.data.issues, overview.data) : []) for (const n of i.nodes) by.set(n, (by.get(n) ?? 0) + 1);
    return by;
  }, [overview.data]);
  const chip: Chip = show ?? "all";
  const count = (c: Chip) => (c === "all" ? list.length : c === "failing" ? list.filter((s) => issuesBy.has(s.path)).length : list.filter((s) => s.tier === c).length);
  const shown = list.filter((s) => chip === "all" || (chip === "failing" ? issuesBy.has(s.path) : s.tier === chip));
  const named = list.find((s) => s.path === skill);
  // Beside the list the first row shows until you pick one; pushed, only what the address names opens.
  const selected = named ?? (frame.split ? shown[0] : undefined);
  useEffect(() => {
    if (named) remember({ kind: "skill", id: named.path, label: named.name });
  }, [named]);
  const pick = (s: Skill) => void navigate({ search: (prev) => ({ ...prev, skill: s.path }), replace: frame.split });
  const blockHere = useBlockInHead();

  const listPart = (
    <>
      <PlaceHead overline={skills.data ? `Skills · ${count3(list.length)}` : "Skills"} title="Skills" count={skills.data ? list.length : undefined} waiting={blockHere} />
      {skills.data && (
        <AppFrameInset>
          <div className="pb-6">
            <FilterChipGroup label="Show" scroll value={chip} onValueChange={(v) => void navigate({ search: (prev) => ({ ...prev, show: v === "all" ? undefined : (v as Exclude<Chip, "all">), skill: undefined }), replace: true })}>
              {(["all", ...TIERS, "failing"] as Chip[]).filter((c) => c === "all" || c === chip || count(c) > 0).map((c) => (
                <FilterChip key={c} value={c} count={count(c)}>{CHIP_WORD[c]}</FilterChip>
              ))}
            </FilterChipGroup>
          </div>
        </AppFrameInset>
      )}
      <ListRead
        name="Skills"
        loadingLabel="Reading the skills"
        read={skills}
        empty={shown.length === 0}
        emptyWords={{ overline: `${CHIP_WORD[chip]} · 0`, title: chip === "all" ? "No skills in this workspace." : `No ${CHIP_WORD[chip].toLowerCase()} here.` }}
        failedTitle="Couldn't read the skills"
      >
        {/* By domain, as the approved redesign lists them: each skill's tile, its name as written, what it does. */}
        <div className="flex flex-col gap-6 pb-8">
          {byDomain(shown).map(([domain, group]) => (
            <section key={domain} aria-label={domain} className="flex flex-col">
              <SectionHeader title={domain} />
              <ul aria-label={`${domain} skills`} className="flex flex-col">
                {group.map((s) => (
                  <ListRow
                    key={s.path}
                    render={<li />}
                    leading={<IconTile size="s" icon="skill-level" />}
                    title={<code className="type-code-inline">{s.name}</code>}
                    meta={[s.description.replace(/\.$/, ""), s.tier, s.hub].filter(Boolean).join(" · ") || undefined}
                    metaStyle="label"
                    status={issuesBy.has(s.path) ? "Failing" : s.triggers === 0 ? "No triggers" : undefined}
                    selected={frame.split && selected?.path === s.path}
                    onClick={() => pick(s)}
                  />
                ))}
              </ul>
            </section>
          ))}
        </div>
      </ListRead>
    </>
  );

  return (
    <ListDetail
      label="Skills"
      thing="a skill"
      list={listPart}
      detail={selected ? <SkillDetail key={selected.path} skill={selected} byName={byName} issues={issuesBy.get(selected.path) ?? 0} onPick={pick} /> : <AppFrameInset><NothingChosen section="Skills" thing="a skill" /></AppFrameInset>}
      open={!!named}
      onBack={() => void navigate({ search: (prev) => ({ ...prev, skill: undefined }) })}
    />
  );
}

function SkillDetail({ skill, byName, issues, onPick }: { skill: Skill; byName: Map<string, Skill>; issues: number; onPick: (s: Skill) => void }) {
  const frame = useAppFrame();
  const data = useSkill(skill);
  const chain = loadChain(skill, byName);
  const size = frame.phone ? "stacked" : "default";
  const hub = skill.hub ? byName.get(skill.hub) : undefined;
  return (
    <DetailColumn
      overline={["Skill", skill.tier, skill.domain].filter(Boolean).join(" · ")}
      title={skill.name}
      link={{ to: "/skills", search: { skill: skill.path }, webPath: skill.path }}
      secondary={[{ label: "Open the page", icon: "document", href: hrefTo("/skill", { path: skill.path }) }]}
      text={[{ label: "Open in Knowledge", icon: "edit", href: hrefTo("/library", { file: skill.path }) }]}
    >
      <div className="flex flex-col gap-8">
        {skill.description && <p className="type-body type-measure">{skill.description}</p>}
        <div className="flex flex-col">
          <FieldRow size={size} label="Hub" action={hub ? <FieldRowAction onClick={() => onPick(hub)}>Open</FieldRowAction> : undefined}>
            {skill.hub ?? "None"}
          </FieldRow>
          <FieldRow size={size} label="Triggers">
            <FieldRowValue truncate="wrap">
              {data.triggers.length
                ? data.triggers.join(", ")
                : skill.triggers
                  ? counted(skill.triggers, "trigger")
                  : "None: it loads only as another skill's prerequisite or hub"}
            </FieldRowValue>
          </FieldRow>
          <FieldRow size={size} label="Checks">
            {issues ? `${counted(issues, "issue")} failing` : "Passing"}
          </FieldRow>
        </div>
        <section aria-labelledby="skill-chain" className="flex flex-col">
          <SectionHeader id="skill-chain" title="Load chain" count={chain.length} />
          <ol className="flex flex-col">
            {chain.map((s, n) => (
              <ListRow
                key={s.path}
                render={<li />}
                index={count3(n + 1)}
                title={s.name}
                status={s.path === skill.path ? "This skill" : s.tier ?? undefined}
                metaStyle="label"
                onClick={s.path === skill.path ? undefined : () => onPick(s)}
              />
            ))}
          </ol>
        </section>
        {/* The rest of its contract (prerequisites, lenses, what a trigger loads, what uses it) is on its page: "Open the page". */}
      </div>
    </DetailColumn>
  );
}
