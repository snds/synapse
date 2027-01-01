// SY-03's main column (Stage L item L1.7, plan 18 §3.1): a note or skill drafted from what the
// workspace already knows. The draft fills the column, because it is what the person approves;
// each line that came from a source carries its number, and the table under it says which file
// each number is, with its hash and what was taken. Drafting never writes: the finished draft is
// a proposal, reviewed where proposals are (SY-04). "Make it a skill" runs the same gathering as a
// skill. The conversation stays in the chat beside it.
//
// The service does the work (`gather_start`, `gather_run`); this page follows it.
import { useEffect, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Link, useSearch } from "@tanstack/react-router";
import {
  AppFrameColumn, AppFrameInset, Badge, Banner, Button, CodeBlock, EmptyState, Field, FieldLabel, Input, SectionHeader, Table, TableBody, TableCell, TableHead,
  TableHeader, TableRow, ToggleGroup, ToggleGroupItem,
} from "@unicron/ui";
import { api, proposalsQuery } from "@/lib/engine";
import {
  blockLabel, draftTitle, offersSkill, overline, shortHash, sourcesTitle, stateLabel, subtitle, whereOf, type GatherKind,
} from "@/lib/gather";
import { DraftInWarpcore } from "@/shared/DraftInWarpcore";
import { useStartGathering } from "@/shared/gather";
import { useOpenPeek } from "@/shared/peek/open";
import { PlaceHead } from "@/shared/PlaceHead";
import type { Gathering } from "@/generated/Gathering";

export function DraftView() {
  const { id, topic, kind } = useSearch({ from: "/draft" });
  return id ? <Draft id={id} /> : <Ask topic={topic ?? ""} kind={kind ?? "note"} />;
}

/** No gathering open: say what to gather, and whether it becomes a note or a skill. */
function Ask({ topic: first, kind: firstKind }: { topic: string; kind: GatherKind }) {
  const [topic, setTopic] = useState(first);
  const [kind, setKind] = useState<GatherKind>(firstKind);
  const { start, starting, error, noAgent } = useStartGathering();
  return (
    <AppFrameColumn>
      <div className="flex flex-col pb-16">
        <PlaceHead overline="Workspace · New draft" title="Gather what you know" size="sm" waiting={false} plain />
        <AppFrameInset>
          <form
            className="flex max-w-xl flex-col gap-6"
            onSubmit={(e) => {
              e.preventDefault();
              if (topic.trim()) void start(topic.trim(), kind);
            }}
          >
            <p className="type-body text-text-secondary">
              Searches your workspace and the sources you have switched on, never the web. The draft comes back as a proposal for you to review.
            </p>
            <Field>
              <FieldLabel htmlFor="gather-topic">What about</FieldLabel>
              <Input id="gather-topic" value={topic} placeholder="Release notes" onChange={(e) => setTopic(e.target.value)} autoFocus />
            </Field>
            <ToggleGroup spacing={0} variant="outline" aria-label="What to draft" value={[kind]} onValueChange={(v: string[]) => v[0] && setKind(v[0] as GatherKind)}>
              <ToggleGroupItem value="note">A note</ToggleGroupItem>
              <ToggleGroupItem value="skill">A skill</ToggleGroupItem>
            </ToggleGroup>
            {error && <Banner tone="critical" title="Couldn't start">{error}</Banner>}
            {noAgent && (
              <p className="type-caption text-text-secondary">
                No agent app is connected. <Link to="/agents">Connect one</Link>
              </p>
            )}
            <div className="flex flex-wrap gap-2">
              <Button type="submit" disabled={!topic.trim() || starting || noAgent}>
                {starting ? "Gathering…" : "Gather"}
              </Button>
              <DraftInWarpcore make={kind} about={topic} />
            </div>
          </form>
        </AppFrameInset>
      </div>
    </AppFrameColumn>
  );
}

/** One gathering: the draft, its sources, and what to do with it. */
function Draft({ id }: { id: string }) {
  const queries = useQueryClient();
  const openPeek = useOpenPeek();
  const skill = useStartGathering();
  const read = useQuery({
    queryKey: ["gather_run", id],
    queryFn: () => api<Gathering>("gather_run", { id }),
    refetchInterval: (q) => (q.state.data?.state === "drafting" ? 1000 : false),
  });
  const g = read.data;
  // A proposal just saved shows in the proposals list too.
  const proposed = g?.state === "proposed";
  useEffect(() => {
    if (proposed) void queries.invalidateQueries({ queryKey: proposalsQuery.queryKey });
  }, [proposed, queries]);

  if (!g) {
    return (
      <AppFrameColumn>
        <div className="flex flex-col pb-16">
          <PlaceHead overline="Workspace · Draft" title="Draft" size="sm" waiting={false} plain />
          <AppFrameInset>
            {read.isError ? (
              <EmptyState tone="critical" title="Couldn't read this draft." body={String(read.error)} actionLabel="Try again" onAction={() => void read.refetch()} />
            ) : (
              <EmptyState title="Reading the draft…" />
            )}
          </AppFrameInset>
        </div>
      </AppFrameColumn>
    );
  }

  const actions = (
    <>
      {g.proposal && (
        <Button onClick={() => openPeek("proposal", g.proposal!)}>Review proposal</Button>
      )}
      {offersSkill(g) && (
        <Button variant="secondary" disabled={skill.starting || !skill.account} onClick={() => void skill.start(g.topic, "skill")}>
          {skill.starting ? "Gathering…" : "Make it a skill"}
        </Button>
      )}
    </>
  );

  return (
    <AppFrameColumn>
      <div className="flex flex-col gap-8 pb-16">
        <PlaceHead
          overline={overline(g)}
          title={draftTitle(g.topic)}
          size="sm"
          status={<Badge>{stateLabel(g)}</Badge>}
          actions={actions}
          below={<p className="type-body text-text-secondary">{subtitle(g)}</p>}
          waiting={false}
          plain
        />
        <AppFrameInset>
          <div className="flex flex-col gap-8">
          {skill.error && <Banner tone="critical" title="Couldn't start the skill">{skill.error}</Banner>}
          {(g.state === "refused" || g.state === "failed") && g.reasons.length > 0 && (
            <Banner tone={g.state === "refused" ? "warning" : "critical"} title={g.state === "refused" ? "Not proposed" : "The agent stopped"}>
              <ul className="flex flex-col gap-1">
                {g.reasons.map((r, i) => (
                  <li key={i} className="whitespace-pre-wrap">{r}</li>
                ))}
              </ul>
            </Banner>
          )}
          {g.state === "nothing-found" ? (
            <EmptyState
              title={`Nothing local on ${g.topic} yet.`}
              body="No note, skill or switched-on source mentions it, so no agent ran. Write a first note, or switch on a source that covers it."
            />
          ) : (
            g.text && <CodeBlock code={g.text} label={blockLabel(g)} copyLabel="Copy the draft" wrap />
          )}
          {g.sources.length > 0 && (
            <section aria-labelledby="draft-sources" className="flex flex-col">
              <SectionHeader id="draft-sources" title={sourcesTitle(g)} count={g.sources.length} />
              <Table label="Sources">
                {/* The drawn widths: 56 for the number, 260 for what it took, the rest for where. */}
                <colgroup>
                  <col className="w-14" />
                  <col />
                  <col className="w-64" />
                </colgroup>
                <TableHeader>
                  <TableRow>
                    <TableHead>#</TableHead>
                    <TableHead>Where</TableHead>
                    <TableHead>What it took</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {g.sources.map((s) => (
                    <TableRow key={s.n}>
                      <TableCell>{s.n}</TableCell>
                      <TableCell>
                        <span className="block break-all">{whereOf(s)}</span>
                        <span className="block type-meta text-text-label" title={s.hash}>{shortHash(s.hash)}</span>
                      </TableCell>
                      <TableCell>
                        {s.took ?? <span className="text-text-label">{g.state === "drafting" ? "Reading" : "Not used"}</span>}
                      </TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            </section>
          )}
          {g.notes.length > 0 && (
            <section aria-labelledby="draft-left-out" className="flex flex-col gap-2">
              <SectionHeader id="draft-left-out" title="Left out" count={g.notes.length} />
              <ul className="flex flex-col gap-1 type-caption text-text-secondary">
                {g.notes.map((n, i) => (
                  <li key={i} className="break-all">{n}</li>
                ))}
              </ul>
            </section>
          )}
          {g.state !== "drafting" && g.state !== "proposed" && (
            <div>
              <Button
                variant="secondary"
                disabled={skill.starting || !skill.account}
                onClick={() => {
                  void queries.invalidateQueries({ queryKey: ["gather_run"] });
                  void skill.start(g.topic, g.kind as GatherKind);
                }}
              >
                Gather again
              </Button>
            </div>
          )}
          </div>
        </AppFrameInset>
      </div>
    </AppFrameColumn>
  );
}
