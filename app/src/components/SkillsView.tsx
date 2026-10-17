import { useQuery } from "@tanstack/react-query";
import { Badge, Input, Spinner, cn } from "@unicron/ui";
import { useNavigate, useSearch } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import { Page, SampleTag } from "@/components/Page";
import { simulateQuery, skillsQuery, SOURCE, type Skill } from "@/lib/engine";

/** Tiers in loading order: foundations first (AGENTS.md's precedence). */
const TIER_ORDER = ["foundation", "hub", "spoke", "cross-cutting"];
const tierRank = (t: string | null) => (t ? (TIER_ORDER.indexOf(t) + 1 || 9) : 10);

function SkillDetail({ skill }: { skill: Skill }) {
  return (
    <div className="flex flex-col gap-4 p-4">
      <div className="flex flex-col gap-1">
        <p className="font-mono text-sm font-semibold">{skill.name}</p>
        <p className="text-sm">{skill.description}</p>
      </div>
      <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 text-sm">
        <dt className="text-muted-foreground">Tier</dt>
        <dd>{skill.tier ?? "Not set"}</dd>
        <dt className="text-muted-foreground">Hub</dt>
        <dd className="font-mono">{skill.hub ?? "None"}</dd>
        <dt className="text-muted-foreground">Domain</dt>
        <dd>{skill.domain ?? "None"}</dd>
        <dt className="text-muted-foreground">Triggers</dt>
        <dd className="tabular-nums">{skill.triggers}</dd>
      </dl>
      <p className="font-mono text-[11px] text-muted-foreground break-all">{skill.path}</p>
    </div>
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
  const groups = new Map<string, Skill[]>();
  for (const s of list) {
    const d = s.domain ?? "No domain";
    groups.set(d, [...(groups.get(d) ?? []), s]);
  }
  const domains = [...groups.keys()].sort((a, b) => (a === "No domain" ? 1 : b === "No domain" ? -1 : a.localeCompare(b)));
  return (
    <Page place="skills" inspectorLabel="Skill" inspector={selected && <SkillDetail skill={selected} />}>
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
