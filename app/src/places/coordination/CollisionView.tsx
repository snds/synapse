// Coordination › a collision (SY-62; Figma page 06 Coordination, frame 8:5463). Two sessions want
// one file: the outcome first in the one Needs You block, with the choice to reverse it; then both
// scores, factor by factor, in the hub's own order (plan 13 §6.3), so the result can be checked;
// then the exact words the waiting agent hears. An advised app (D266) is warned and its commit is
// blocked; it is never said to be stopped.
//
// "Let … go first" is the existing `session_pin` (a person's word comes first in the score). The
// hub has no number out of 100: the score is ordered factors, the first that differs decides.
//
// Unicron parts: PlaceHead, NeedsYou, SectionHeader, Table, Badge, Button, CodeBlock, Banner.
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate, useSearch } from "@tanstack/react-router";
import {
  AppFrameColumn, AppFrameInset, Badge, Banner, Button, CodeBlock, NeedsYou, SectionHeader, Table, TableBody, TableCell, TableHead, TableHeader, TableRow, toast,
} from "@unicron/ui";
import type { CoordCollision } from "@/generated/CoordCollision";
import type { CoordSide } from "@/generated/CoordSide";
import { api } from "@/lib/engine";
import { PlaceHead } from "@/shared/PlaceHead";
import { FACTOR_LABELS, appName, until } from "./words";

const fileName = (p: string) => p.split("/").pop() || p;
const sideName = (s: CoordSide) => appName(s.surface);

export function CollisionView() {
  const qc = useQueryClient();
  const navigate = useNavigate({ from: "/coordination" });
  const { session, path } = useSearch({ from: "/coordination" });
  const q = useQuery({
    queryKey: ["coord_collision", session, path],
    queryFn: () => api<CoordCollision>("coord_collision", { session, path }),
    enabled: !!session,
    refetchInterval: 5_000,
    retry: false,
  });
  const first = useMutation({
    mutationFn: (id: string) => api<boolean>("session_pin", { id, on: true }),
    onSuccess: () => {
      toast.success("Put first. It carries on at its next write.");
      void qc.invalidateQueries({ queryKey: ["coord_sessions"] });
      void navigate({ search: {} });
    },
  });
  const c = q.data;
  const back = () => void navigate({ search: {} });
  if (!c) {
    return (
      <AppFrameColumn>
        <div className="flex flex-col gap-8 pb-16">
          <PlaceHead overline="06 // Coordination // Collision" title="Collision" waiting={false} />
          <AppFrameInset>
            {q.isError ? (
              <div className="flex flex-col gap-4">
                <p className="type-body text-text-body">{(q.error as Error).message}</p>
                <div><Button variant="secondary" onClick={back}>Back to live sessions</Button></div>
              </div>
            ) : (
              <p className="type-body text-text-secondary">Reading the collision…</p>
            )}
          </AppFrameInset>
        </div>
      </AppFrameColumn>
    );
  }
  const name = fileName(c.path);
  const [a, b] = [c.continues, c.waits];
  const end = until(c.held_s);
  const keys = [...new Set([...a.score.factors, ...b.score.factors].map((f) => f.key))];
  const words = (s: CoordSide, k: string) => s.score.factors.find((f) => f.key === k)?.words ?? "—";
  const stopped = b.control === "enforced" ? "was stopped" : "was warned";
  return (
    <AppFrameColumn>
      <div className="flex flex-col gap-8 pb-16">
        <PlaceHead
          overline="06 // Coordination // Collision"
          title="Two sessions, one file"
          waiting={false}
          below={<p className="type-body text-text-secondary">{`${sideName(a)} and ${sideName(b)} were both about to change ${name}. The higher score carries on.`}</p>}
        />
        <AppFrameInset>
          <div className="flex flex-col gap-8">
            {first.error && <Banner tone="critical" title={(first.error as Error).message} />}
            <NeedsYou look="card"
              title={`Needs you // ${sideName(b)} is waiting`}
              body={`${sideName(a)} carries on. ${sideName(b)} ${stopped}, and git blocks its commit to ${name}${end ? ` until ${end}` : " until you decide"}.`}
              action={<Button variant="default" onClick={back}>Keep it this way</Button>}
              secondaryAction={
                b.here ? (
                  <Button variant="secondary" loading={first.isPending} onClick={() => first.mutate(b.session)}>{`Let ${sideName(b)} go first`}</Button>
                ) : undefined
              }
            />
            <section aria-label="The scores" className="flex flex-col">
              <SectionHeader title="The scores" />
              <Table label="The scores, factor by factor">
                <TableHeader>
                  <TableRow>
                    <TableHead>What counts</TableHead>
                    <TableHead>{sideName(a)}</TableHead>
                    <TableHead>{sideName(b)}</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {keys.map((k) => (
                    <TableRow key={k}>
                      <TableCell>{FACTOR_LABELS[k] ?? k}</TableCell>
                      <TableCell>{words(a, k)}</TableCell>
                      <TableCell>{words(b, k)}</TableCell>
                    </TableRow>
                  ))}
                  <TableRow>
                    <TableCell>Control</TableCell>
                    <TableCell>{a.control === "enforced" ? "Enforced" : "Advised"}</TableCell>
                    <TableCell>{b.control === "enforced" ? "Enforced" : "Advised"}</TableCell>
                  </TableRow>
                  <TableRow>
                    <TableCell>Result</TableCell>
                    <TableCell><Badge tone="live">Carries on</Badge></TableCell>
                    <TableCell><Badge>Waits</Badge></TableCell>
                  </TableRow>
                </TableBody>
              </Table>
              <p className="type-caption pt-3 text-text-secondary">{c.why}</p>
            </section>
            <section aria-label={`What ${sideName(b)} is told`} className="flex flex-col gap-3">
              <SectionHeader title={`What ${sideName(b)} is told`} />
              <CodeBlock code={c.told} label={`Notice to ${sideName(b)}`} copy={false} wrap />
            </section>
          </div>
        </AppFrameInset>
      </div>
    </AppFrameColumn>
  );
}
