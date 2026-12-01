// Coordination (Stage L item L5.19, D247; Figma "Synapse — Stage L designs", page 06 Coordination).
// Live sessions by machine (SY-60, frame 8:1912) and claims and leases (SY-61, 8:2159) are the
// place's two views; a collision (SY-62, 8:5463), a handoff (SY-63, 8:5667) and the family tree
// (SY-64, 8:7670) open from them. The engine is sy-hub, through the service's `coord_*` methods;
// the hub is advisory (D239), so an unreadable hub shows an empty list, never a stop.
//
// Unicron parts: PlaceHead, ViewsRow (line tabs), NeedsYou, SectionHeader, Table, Badge, Button,
// FilterChipGroup, FilterChip, Banner.
import { useQuery } from "@tanstack/react-query";
import { useNavigate, useSearch } from "@tanstack/react-router";
import {
  AppFrameColumn, AppFrameInset, Badge, Banner, Button, FilterChip, FilterChipGroup, NeedsYou, SectionHeader,
  Table, TableBody, TableCell, TableHead, TableHeader, TableRow,
} from "@unicron/ui";
import type { CoordClaims } from "@/generated/CoordClaims";
import type { CoordSessions } from "@/generated/CoordSessions";
import { api } from "@/lib/engine";
import { ViewsRow } from "@/shared/list-detail";
import { PlaceHead } from "@/shared/PlaceHead";
import { CollisionView } from "./CollisionView";
import { FamilyView } from "./FamilyView";
import { HandoffView } from "./HandoffView";
import {
  KINDS, KIND_CHIPS, appName, claimState, claimsWord, clock, controlWord, filtered, itemWords, kindCounts, kindWord, left, machineName,
  pauseSentence, stateWord, workingOn, writeWord,
} from "./words";

export const SESSIONS = ["coord_sessions"] as const;
export const CLAIMS = ["coord_claims"] as const;

const VIEWS = [
  { id: "sessions", label: "Live sessions" },
  { id: "claims", label: "Claims and leases" },
  { id: "family", label: "Family tree" },
] as const;

export function CoordinationView() {
  const { view } = useSearch({ from: "/coordination" });
  if (view === "collision") return <CollisionView />;
  if (view === "handoff") return <HandoffView />;
  if (view === "family") return <FamilyView views={<Views />} />;
  return view === "claims" ? <ClaimsView /> : <SessionsView />;
}

function Views() {
  return <ViewsRow label="Coordination's views" param="view" views={VIEWS} clears={["session", "path", "kind", "project"]} />;
}

/** SY-60: every agent session running now, by machine. */
function SessionsView() {
  const navigate = useNavigate({ from: "/coordination" });
  const q = useQuery({ queryKey: SESSIONS, queryFn: () => api<CoordSessions>("coord_sessions"), refetchInterval: 5_000 });
  const d = q.data;
  const pause = d?.paused[0];
  const machines = (d?.machines ?? []).filter((m) => m.this || m.sessions.length > 0);
  const total = machines.reduce((n, m) => n + m.sessions.length, 0);
  return (
    <AppFrameColumn>
      <div className="flex flex-col gap-8 pb-16">
        <PlaceHead
          overline="06 // Coordination"
          title="Live sessions"
          waiting={!pause}
          below={
            <>
              <p className="type-body text-text-secondary">Every agent session running now, by machine.</p>
              <Views />
            </>
          }
        />
        <AppFrameInset>
          <div className="flex flex-col gap-8">
            {q.error && <Banner tone="critical" title={(q.error as Error).message} />}
            {pause && (
              <NeedsYou look="card"
                title={`Needs you // ${d!.paused.length} write${d!.paused.length === 1 ? "" : "s"} paused`}
                body={pauseSentence(pause)}
                action={
                  <Button variant="default" onClick={() => void navigate({ search: { view: "collision", session: pause.session, path: pause.path } })}>
                    See the collision
                  </Button>
                }
              />
            )}
            {machines.map((m) => (
              <section key={m.device} aria-label={machineName(m.name, m.device)} className="flex flex-col">
                <SectionHeader title={m.this ? `${machineName(m.name, m.device)} // this device` : machineName(m.name, m.device)} count={m.sessions.length} />
                {m.sessions.length === 0 ? (
                  <p className="type-body py-3 text-text-secondary">No sessions running.</p>
                ) : (
                  <Table label={`Sessions on ${machineName(m.name, m.device)}`} selectable>
                    <TableHeader>
                      <TableRow>
                        <TableHead>App</TableHead>
                        <TableHead>Working on</TableHead>
                        <TableHead>Claims</TableHead>
                        <TableHead>Started</TableHead>
                        <TableHead>Control</TableHead>
                        <TableHead>State</TableHead>
                      </TableRow>
                    </TableHeader>
                    <TableBody>
                      {m.sessions.map((s) => (
                        <TableRow key={s.id} onClick={() => void navigate({ search: { view: "family", session: s.id, project: s.project } })}>
                          <TableCell>{appName(s.surface)}</TableCell>
                          <TableCell>{workingOn(s)}</TableCell>
                          <TableCell>{claimsWord(s.claims)}</TableCell>
                          <TableCell>{clock(s.started)}</TableCell>
                          <TableCell><Badge tone={s.control === "enforced" ? "warning" : null}>{controlWord(s.control)}</Badge></TableCell>
                          <TableCell><Badge tone={s.state === "working" ? "live" : s.state === "paused" ? "warning" : null}>{stateWord(s)}</Badge></TableCell>
                        </TableRow>
                      ))}
                    </TableBody>
                  </Table>
                )}
              </section>
            ))}
            {q.isSuccess && total === 0 && machines.length <= 1 && (
              <p className="type-caption text-text-secondary">Sessions show here when an app wired to this workspace starts one.</p>
            )}
          </div>
        </AppFrameInset>
      </div>
    </AppFrameColumn>
  );
}

/** SY-61: what each session has claimed, and until when. */
function ClaimsView() {
  const navigate = useNavigate({ from: "/coordination" });
  const { kind } = useSearch({ from: "/coordination" });
  const q = useQuery({ queryKey: CLAIMS, queryFn: () => api<CoordClaims>("coord_claims"), refetchInterval: 5_000 });
  const sessions = useQuery({ queryKey: SESSIONS, queryFn: () => api<CoordSessions>("coord_sessions"), refetchInterval: 5_000 });
  const rows = q.data?.rows ?? [];
  const names = new Map((sessions.data?.machines ?? []).map((m) => [m.device, machineName(m.name, m.device)]));
  const contest = q.data?.contested[0];
  const counts = kindCounts(rows);
  const shown = filtered(rows, kind);
  const holder = (r: { surface: string; device: string }) => `${appName(r.surface)} · ${names.get(r.device) ?? r.device}`;
  return (
    <AppFrameColumn>
      <div className="flex flex-col gap-8 pb-16">
        <PlaceHead
          overline="06 // Coordination"
          title="Claims and leases"
          waiting={!contest}
          below={
            <>
              <p className="type-body text-text-secondary">What each session has claimed, and until when.</p>
              <Views />
            </>
          }
        />
        <AppFrameInset>
          <div className="flex flex-col gap-6">
            {q.error && <Banner tone="critical" title={(q.error as Error).message} />}
            {contest && (
              <NeedsYou look="card"
                title={`Needs you // ${q.data!.contested.length} contested claim${q.data!.contested.length === 1 ? "" : "s"}`}
                body={`${names.get(contest.a.device) ?? contest.a.device} and ${names.get(contest.b.device) ?? contest.b.device} both claimed ${contest.item} while they could not reach each other. Both carried on. ${appName(
                  contest.continues === contest.a.session ? contest.a.surface : contest.b.surface,
                )} leads on the score; git keeps both sets of edits for you to check.`}
                action={
                  <Button
                    variant="default"
                    onClick={() => void navigate({ search: { view: "family", session: contest.continues, project: contest.a.project } })}
                  >
                    Compare the two
                  </Button>
                }
              />
            )}
            <FilterChipGroup
              label="Show"
              scroll
              value={kind ?? "all"}
              onValueChange={(v) => void navigate({ search: (prev) => ({ ...prev, kind: v === "all" ? undefined : (v as (typeof KINDS)[number]) }), replace: true })}
            >
              <FilterChip value="all" count={counts.all}>All</FilterChip>
              {KINDS.map((k) => <FilterChip key={k} value={k} count={counts[k]}>{KIND_CHIPS[k]}</FilterChip>)}
            </FilterChipGroup>
            {q.isSuccess && shown.length === 0 ? (
              <p className="type-body text-text-secondary">Nothing is claimed.</p>
            ) : (
              <Table label="Claims and leases">
                <TableHeader>
                  <TableRow>
                    <TableHead>Item</TableHead>
                    <TableHead>Kind</TableHead>
                    <TableHead>Held by</TableHead>
                    <TableHead>Who can write</TableHead>
                    <TableHead>Time left</TableHead>
                    <TableHead>State</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {shown.map((r) => {
                    const word = claimState(r);
                    return (
                      <TableRow key={r.id}>
                        <TableCell>{itemWords(r)}</TableCell>
                        <TableCell>{kindWord(r.kind)}</TableCell>
                        <TableCell>{holder(r)}</TableCell>
                        <TableCell>{writeWord(r.write)}</TableCell>
                        <TableCell>{left(r.left_s)}</TableCell>
                        <TableCell><Badge tone={r.state === "contested" ? "critical" : word === "Held" ? "live" : null}>{word}</Badge></TableCell>
                      </TableRow>
                    );
                  })}
                </TableBody>
              </Table>
            )}
          </div>
        </AppFrameInset>
      </div>
    </AppFrameColumn>
  );
}
