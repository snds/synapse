// Research my public work (Stage L item L6.3; plan 18 §7.2, D265; SY-83).
// - On the left, the links the person gave, as fields: the search covers only these. Under each,
//   what will be read from it before a search, and what happened after one. The limits sit beside
//   them in an info banner. "Add another link" (five at most) and "Paste a short bio instead".
// - On the right, the results as a checklist: each finding in Synapse's words, its source line
//   under it, and its state as a word (Kept, Rejected). Unsure ones start unticked. What was
//   dropped (guesses with no source, private details, copied text) is counted, never shown.
// - Skip and "paste a short bio" are equal ways out; the step is optional.
//
// The engine reads the links (`research_run`): read-only, no sign-in, no cookies, within a budget,
// following robots.txt, each address checked and pinned. Findings come from the local rules.
// Only when the person ticks "Let my agent read these pages" (off by default, shown only with an
// agent app connected) does the agent read the same pages as fenced data (`research_ask` with
// `consent: true`, followed with `bridge_run`); its findings come back checked against the pages
// (`research_said`), unticked. Only what the person keeps goes on to the setup.
import { useEffect, useMemo, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Link, useNavigate } from "@tanstack/react-router";
import { Badge, Banner, Button, Checkbox, Icon, ListRow, SectionHeader, Skeleton, TextField, buttonVariants, cn } from "@unicron/ui";
import type { BridgeAccount } from "@/generated/BridgeAccount";
import type { BridgeRun } from "@/generated/BridgeRun";
import type { Research } from "@/generated/Research";
import type { ResearchBudget } from "@/generated/ResearchBudget";
import type { ResearchDropped } from "@/generated/ResearchDropped";
import type { ResearchFinding } from "@/generated/ResearchFinding";
import type { ResearchLink } from "@/generated/ResearchLink";
import type { ResearchReport } from "@/generated/ResearchReport";
import { agentLabel, chatAccount } from "@/lib/chat";
import { api } from "@/lib/engine";
import { load as loadInterview, storage } from "@/lib/interview";
import {
  MAX_LINKS, added, agentMayRead, budgetLine, consentLine, droppedLine, filled, footerLine, keepLabel, load, ran, save, sourceLine, startLinks, toggle, type Saved,
} from "@/lib/research";
import { Frame, Head } from "./StartView";
import { PATH } from "./route";

const accountsQuery = { queryKey: ["bridge_agents"], queryFn: () => api<{ accounts: BridgeAccount[] }>("bridge_agents"), staleTime: 30_000 };

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

/** The step as this window holds it, saved on every change. */
function useSaved(): [Saved, (f: (s: Saved) => Saved) => void] {
  const [saved, setSaved] = useState<Saved>(() => {
    const s = load(storage());
    const answer = loadInterview(storage()).replies.find((r) => r.question === "research" && !r.follow_up)?.text;
    return { ...s, links: startLinks(s, answer) };
  });
  useEffect(() => save(storage(), saved), [saved]);
  return [saved, (f) => setSaved((s) => f(s))];
}

/** SY-83. */
export function ResearchStep() {
  const navigate = useNavigate();
  const [saved, update] = useSaved();
  const links = useMemo(() => filled(saved.links), [saved.links]);
  const listed = useQuery({
    queryKey: ["research_links", links],
    queryFn: () => api<{ links: ResearchLink[]; budget: ResearchBudget }>("research_links", { links }),
    staleTime: Infinity,
  });
  const accounts = useQuery(accountsQuery);
  const account = chatAccount(accounts.data?.accounts ?? []);
  const [reports, setReports] = useState<ResearchReport[] | null>(null);
  const [searching, setSearching] = useState(false);
  const [agent, setAgent] = useState<"reading" | null>(null);
  const [error, setError] = useState<string | null>(null);
  const live = useRef(true);
  useEffect(() => () => void (live.current = false), []);

  const readable = (listed.data?.links ?? []).filter((l) => !l.refused).length;

  const search = async () => {
    setSearching(true);
    setError(null);
    try {
      const r = await api<Research & { id: string }>("research_run", { links });
      if (!live.current) return;
      setReports(r.links);
      update((s) => ran(s, { id: r.id, findings: r.findings, dropped: r.dropped }));
      setSearching(false);
      if (account && agentMayRead(saved, true) && r.used.pages > 0) await agentPass(account, r.id);
    } catch (e) {
      if (live.current) setError(String(e));
    } finally {
      if (live.current) setSearching(false);
    }
  };

  // The agent looks for more in the same pages; what it finds comes back checked, unticked.
  const agentPass = async (a: BridgeAccount, research: string) => {
    setAgent("reading");
    try {
      const started = await api<{ run: BridgeRun }>("research_ask", { id: a.id, research, consent: true });
      for (let run = started.run; run.state === "running" && live.current; run = await api<BridgeRun>("bridge_run", { id: run.id })) await wait(800);
      const said = await api<{ findings: ResearchFinding[]; dropped: ResearchDropped }>("research_said", { run: started.run.id });
      if (live.current) update((s) => (s.run?.id === research ? added(s, said.findings, said.dropped) : s));
    } catch {
      // Synapse's own findings stand.
    } finally {
      if (live.current) setAgent(null);
    }
  };

  const leave = (done: Saved["done"]) => {
    update((s) => ({ ...s, done }));
    void navigate({ to: PATH, search: { view: "setup" } });
  };

  const bio = saved.mode === "bio";
  const findings = saved.run?.findings ?? [];
  const dropped = droppedLine(saved.run?.dropped);
  const kept = new Set(saved.kept);

  return (
    <Frame
      step={{ current: 2, total: 4, title: "About you", sub: "public work, optional" }}
      action={<Link to={PATH} className={cn(buttonVariants({ variant: "secondary" }))}>Save and exit</Link>}
      footer={
        <>
          <p className="type-caption flex-1 text-text-secondary">{footerLine(saved)}</p>
          <Button variant="secondary" onClick={() => leave("skipped")}>Skip this step</Button>
          <Button disabled={bio ? !saved.bio.trim() : !saved.run || searching} onClick={() => leave(bio ? "bio" : "kept")}>{keepLabel(saved)}</Button>
        </>
      }
    >
      <Head overline="Step 2 of 4 // About you · public work, optional" title="Research my public work" line="Searches only the links you add. Keep or reject each result." />
      <div className="flex flex-col gap-12 lg:flex-row lg:items-start">
        <section aria-label={bio ? "Short bio" : "Links to search"} className="flex w-full shrink-0 flex-col gap-4 lg:w-105">
          {bio ? (
            <>
              <SectionHeader title="Short bio" />
              <TextField multiline minRows={6} label="About you, in a few lines" value={saved.bio} maxLength={400} helper={`${saved.bio.length} of 400 characters`} onChange={(e) => update((s) => ({ ...s, bio: e.target.value }))} />
              <div>
                <Button variant="secondary" onClick={() => update((s) => ({ ...s, mode: "links" }))}>Search links instead</Button>
              </div>
            </>
          ) : (
            <>
              <SectionHeader title="Links to search" count={links.length} />
              {saved.links.map((value, n) => {
                const given = value.trim();
                const report = reports?.find((r) => r.given === given);
                const listing = listed.data?.links.find((l) => l.given === given);
                const refused = report ? report.state === "refused" : listing?.refused;
                const line = report?.note ?? listing?.reads;
                return (
                  <TextField
                    key={n}
                    label={`Link ${n + 1}`}
                    value={value}
                    placeholder="github.com/you"
                    inputMode="url"
                    autoComplete="off"
                    spellCheck={false}
                    helper={!refused && given ? line : undefined}
                    error={refused && given ? line : undefined}
                    trailing={saved.links.length > 1 ? <Button variant="ghost" size="sm" aria-label={`Remove link ${n + 1}`} onClick={() => update((s) => ({ ...s, links: s.links.filter((_, i) => i !== n) }))}><Icon name="close" /></Button> : undefined}
                    onChange={(e) => update((s) => ({ ...s, links: s.links.map((l, i) => (i === n ? e.target.value : l)) }))}
                  />
                );
              })}
              {listed.data && <Banner tone="info" size="compact" title="Limits">{budgetLine(listed.data.budget)}</Banner>}
              {account && (
                <div className="flex flex-col gap-1">
                  <label className="flex items-center gap-2.5">
                    <Checkbox
                      checked={saved.agent}
                      onCheckedChange={(v: boolean) => {
                        update((s) => ({ ...s, agent: v }));
                        if (v && saved.run && !agent && !searching) void agentPass(account, saved.run.id);
                      }}
                    />
                    <span className="type-ui text-text-body">Let my agent read these pages</span>
                  </label>
                  <p className="type-caption text-text-secondary">{consentLine(agentLabel(account.kind))}</p>
                </div>
              )}
              <div className="flex flex-wrap gap-3">
                <Button variant="secondary" disabled={saved.links.length >= MAX_LINKS} onClick={() => update((s) => ({ ...s, links: [...s.links, ""] }))}>
                  <Icon name="add" />
                  Add another link
                </Button>
                <Button variant={saved.run ? "secondary" : "default"} disabled={readable === 0 || searching} onClick={() => void search()}>
                  {saved.run ? "Search again" : readable === 0 ? "Search these links" : readable === 1 ? "Search this link" : `Search ${readable} links`}
                </Button>
              </div>
              <div>
                <Button variant="secondary" onClick={() => update((s) => ({ ...s, mode: "bio" }))}>Paste a short bio instead</Button>
              </div>
            </>
          )}
        </section>
        {!bio && (
          <section aria-label="Results" className="flex min-w-0 flex-1 flex-col">
            <SectionHeader title="Results" count={findings.length} />
            {error && <Banner tone="critical" title="Couldn't search the links">{error}</Banner>}
            {searching ? (
              <div className="flex flex-col gap-2 py-4">
                <Skeleton variant="row" />
                <Skeleton variant="row" />
                <Skeleton variant="row" />
              </div>
            ) : !saved.run ? (
              <p className="type-caption py-4 text-text-secondary">Nothing searched yet.</p>
            ) : (
              <>
                <ul className="flex flex-col">
                  {findings.map((f) => {
                    const on = kept.has(f.id);
                    return (
                      <ListRow
                        key={f.id}
                        render={<li />}
                        leading={<Checkbox aria-label={`Keep: ${f.fact}`} checked={on} onCheckedChange={(v: boolean) => update((s) => toggle(s, f.id, v))} />}
                        title={f.fact}
                        detail={sourceLine(f)}
                        badge={<Badge tone={on ? "live" : "neutral"}>{on ? "Kept" : "Rejected"}</Badge>}
                      />
                    );
                  })}
                </ul>
                {findings.length === 0 && <p className="type-caption py-4 text-text-secondary">No results from these links.</p>}
                {agent && account && <p className="type-caption pt-4 text-text-secondary">{agentLabel(account.kind)} is reading the same pages…</p>}
                {dropped && <p className="type-caption pt-4 text-text-secondary">{dropped}</p>}
              </>
            )}
          </section>
        )}
      </div>
    </Frame>
  );
}
