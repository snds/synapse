// Coordination › a handoff (SY-63; Figma page 06 Coordination, frame 8:5667). The three things a
// handoff writes (plan 18 §6.2), in the order the next agent needs them: who it goes to, the baton
// it reads first, the prompt to paste, then the notice every other live session gets.
//
// For a live session with no handoff yet: the "Hand to" chips list only live apps (any machine),
// and "Next action" is what the baton's Live handoff will say. Sending is `handoff_offer`: every
// live lease the session holds is kept for the next session, and the baton's change waits as a
// proposal (nothing is written until it is applied). Once offered, the view shows the handoff, with
// its prompt to copy and Cancel.
//
// Unicron parts: PlaceHead, FilterChipGroup and FilterChip (the chips), TextField, SectionHeader,
// CodeBlock, Button, Banner.
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate, useSearch } from "@tanstack/react-router";
import { AppFrameColumn, AppFrameInset, Banner, Button, CodeBlock, FilterChip, FilterChipGroup, SectionHeader, TextField, toast } from "@unicron/ui";
import { useState } from "react";
import type { CoordSessions } from "@/generated/CoordSessions";
import type { Handoff } from "@/generated/Handoff";
import { api } from "@/lib/engine";
import { PlaceHead } from "@/shared/PlaceHead";
import { appName, clock, machineName } from "./words";

type Target = { surface: string; device: string; name: string | null; this: boolean; session: string | null };
type Handoffs = { handoffs: Handoff[]; targets: Target[] };

const HANDOFFS = ["coord_handoffs"] as const;
const key = (t: Target) => `${t.surface}@${t.device}`;

export function HandoffView() {
  const qc = useQueryClient();
  const navigate = useNavigate({ from: "/coordination" });
  const { session } = useSearch({ from: "/coordination" });
  const q = useQuery({ queryKey: HANDOFFS, queryFn: () => api<Handoffs>("coord_handoffs"), refetchInterval: 5_000 });
  const live = useQuery({ queryKey: ["coord_sessions"], queryFn: () => api<CoordSessions>("coord_sessions") });
  const me = live.data?.machines.flatMap((m) => m.sessions).find((s) => s.id === session);
  const offered = q.data?.handoffs.find((h) => h.from.session === session && h.state === "offered");
  const targets = (q.data?.targets ?? []).filter((t) => t.session !== session);
  const [to, setTo] = useState<string | null>(null);
  const [next, setNext] = useState("");
  const chosen = targets.find((t) => key(t) === to) ?? targets[0];
  const send = useMutation({
    mutationFn: () =>
      api<{ handoff: Handoff; proposal: { id: string } | null }>("handoff_offer", {
        session,
        to_surface: chosen!.surface,
        to_session: chosen!.session ?? undefined,
        next,
      }),
    onSuccess: (r) => {
      toast.success(r.proposal ? "Handed off. The baton's change waits in your proposals." : "Handed off.");
      void qc.invalidateQueries({ queryKey: HANDOFFS });
      void qc.invalidateQueries({ queryKey: ["coord_claims"] });
    },
  });
  const cancel = useMutation({
    mutationFn: (id: string) => api<Handoff>("handoff_cancel", { id }),
    onSuccess: () => {
      toast.success("Handoff cancelled. The leases went back.");
      void qc.invalidateQueries({ queryKey: HANDOFFS });
    },
  });
  const project = offered?.project ?? me?.project ?? "this session";
  const err = (q.error ?? send.error ?? cancel.error) as Error | null;
  const from = appName(offered?.from.surface ?? me?.surface);
  const toName = offered ? appName(offered.to.surface) : chosen ? appName(chosen.surface) : "the next app";

  return (
    <AppFrameColumn>
      <div className="flex flex-col gap-8 pb-16">
        <PlaceHead
          overline="06 // Coordination // Handoff"
          title={`Hand off ${project}`}
          waiting={false}
          actions={
            offered ? (
              <Button variant="outline" loading={cancel.isPending} onClick={() => cancel.mutate(offered.id)}>Cancel the handoff</Button>
            ) : (
              <Button disabled={!chosen || !next.trim() || !me} loading={send.isPending} onClick={() => send.mutate()}>{`Send to ${toName}`}</Button>
            )
          }
          below={
            <p className="type-body text-text-secondary">
              {offered
                ? `${from} handed ${project} to ${toName} at ${clock(offered.at)}. The baton, the notice and the prompt are below.`
                : `${from} is ending. The next agent gets the baton, a notice goes to every live session, and a prompt is ready to paste.`}
            </p>
          }
        />
        <AppFrameInset>
          <div className="flex flex-col gap-8">
            {err && <Banner tone="critical" title={err.message} />}
            {!offered && !me && live.isSuccess && (
              <div className="flex flex-col gap-3">
                <p className="type-body text-text-body">Only a live session on this machine can hand off.</p>
                <div><Button variant="secondary" onClick={() => void navigate({ search: {} })}>Back to live sessions</Button></div>
              </div>
            )}
            {!offered && me && (
              <>
                {targets.length === 0 ? (
                  <p className="type-body text-text-secondary">No other app is running. Start the next session, then hand off.</p>
                ) : (
                  <FilterChipGroup label="Hand to" value={chosen ? key(chosen) : ""} onValueChange={(v) => setTo(String(v))}>
                    {targets.map((t) => (
                      <FilterChip key={key(t)} value={key(t)}>{`${appName(t.surface)} · ${machineName(t.name, t.device)}`}</FilterChip>
                    ))}
                  </FilterChipGroup>
                )}
                <section aria-label="The baton" className="flex flex-col gap-3">
                  <SectionHeader title="The baton" />
                  <TextField
                    label="Next action"
                    value={next}
                    onChange={(e) => setNext(e.target.value)}
                    placeholder="What the next session does first"
                  />
                </section>
              </>
            )}
            {offered && (
              <>
                <section aria-label="The baton" className="flex flex-col gap-3">
                  <SectionHeader title="The baton" />
                  <CodeBlock
                    code={offered.fields.map((f) => `${f.label}: ${f.value}`).join("\n") || "—"}
                    label={offered.baton ? `${offered.baton} // Live handoff` : "Live handoff"}
                    copy={false}
                    wrap
                  />
                </section>
                <section aria-label={`Ready prompt for ${toName}`} className="flex flex-col gap-3">
                  <SectionHeader title={`Ready prompt for ${toName}`} />
                  <CodeBlock code={offered.prompt} label={`Paste into ${toName}`} copyLabel="Copy the prompt" wrap />
                </section>
                <section aria-label="Notice to the other sessions" className="flex flex-col gap-3">
                  <SectionHeader title="Notice to the other sessions" count={offered.told.length} />
                  <p className="type-body text-text-body">{offered.notice}</p>
                  {offered.leases.length > 0 && (
                    <ul className="flex flex-col gap-1">
                      {offered.leases.map((l) => (
                        <li key={l.lease} className="type-caption text-text-secondary">{`${l.target} · ${l.state === "let-go" ? "let go" : l.state === "kept" ? "moves with it" : l.state}`}</li>
                      ))}
                    </ul>
                  )}
                </section>
              </>
            )}
          </div>
        </AppFrameInset>
      </div>
    </AppFrameColumn>
  );
}
