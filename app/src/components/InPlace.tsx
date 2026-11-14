import { createContext, useCallback, useContext, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate, useRouterState } from "@tanstack/react-router";
import { Icon } from "@unicron/ui";
import { DetailSheet } from "@/components/DetailSheet";
import { IssueDetails, ProposalDetails } from "@/components/Inspector";
import { SeverityIcon } from "@/components/Status";
import { useRemedyContext } from "@/components/Remedies";
import { issuePlace, overviewQuery, proposalsQuery } from "@/lib/engine";
import { byRemedy, counted, REMEDY } from "@/lib/remedy";
import { plain } from "@/lib/rich";

/**
 * Open the thing in place (Sean's feedback, 2026-10-28, f-open-in-place): an action that would go
 * to another page only to open a sheet there opens that sheet where you are. The sheet links to its
 * source, which goes to the page with the same sheet open.
 */
export type InPlaceTarget = { kind: "fix"; id: string } | { kind: "issue"; id: string; fromDecisions?: boolean } | { kind: "decisions" };

type Source = { label: string; go: () => void };

const OpenContext = createContext<(t: InPlaceTarget) => void>(() => {});
const SourceContext = createContext<Source | null>(null);

/** Opens a sheet in place. On the sheet's own page, opening it there is the same thing. */
export const useOpenInPlace = () => useContext(OpenContext);

/** The source link a sheet shows while it's open in place (DetailSheet reads it). */
export const useInPlaceSource = () => useContext(SourceContext);

/** Where each target's sheet lives: Health, with that sheet open. */
function useGoToSource() {
  const navigate = useNavigate();
  return useCallback(
    (t: InPlaceTarget) =>
      t.kind === "fix" ? void navigate({ to: "/health", search: { tab: "fixes", fix: t.id } })
      : t.kind === "issue" ? void navigate({ to: "/health", search: { issue: t.id } })
      : void navigate({ to: "/health", search: { remedy: "decision" } }),
    [navigate],
  );
}

/** True on the page a target's sheet belongs to, where it opens through the address instead. */
export function useOnHealth() {
  return useRouterState({ select: (s) => s.location.pathname }) === "/health";
}

/** Holds the one sheet open in place, for the whole shell. */
export function InPlaceProvider({ children }: { children: React.ReactNode }) {
  const [target, setTarget] = useState<InPlaceTarget | null>(null);
  const toSource = useGoToSource();
  const onHealth = useOnHealth();
  const open = useCallback((t: InPlaceTarget) => (onHealth ? toSource(t) : setTarget(t)), [onHealth, toSource]);
  // Leaving for another page closes it: the sheet belonged to where you were.
  const path = useRouterState({ select: (s) => s.location.pathname });
  const [openedOn, setOpenedOn] = useState(path);
  if (path !== openedOn) {
    setOpenedOn(path);
    if (target) setTarget(null);
  }
  const close = () => setTarget(null);
  const source: Source | null = target && { label: "Review the source in Health", go: () => toSource(target) };
  return (
    <OpenContext.Provider value={open}>
      {children}
      <SourceContext.Provider value={source}>
        {target?.kind === "fix" && <FixInPlace id={target.id} onClose={close} />}
        {target?.kind === "issue" && (
          <IssueInPlace id={target.id} onClose={close} onBack={target.fromDecisions ? () => setTarget({ kind: "decisions" }) : undefined} />
        )}
        {target?.kind === "decisions" && <DecisionsSheet open onClose={close} onPick={(id) => setTarget({ kind: "issue", id, fromDecisions: true })} />}
      </SourceContext.Provider>
    </OpenContext.Provider>
  );
}

function FixInPlace({ id, onClose }: { id: string; onClose: () => void }) {
  const proposals = useQuery(proposalsQuery);
  return <ProposalDetails proposal={proposals.data?.find((p) => p.id === id)} onClose={onClose} />;
}

function IssueInPlace({ id, onClose, onBack }: { id: string; onClose: () => void; onBack?: () => void }) {
  const overview = useQuery(overviewQuery);
  return <IssueDetails issue={overview.data?.issues.find((i) => i.id === id)} onClose={onClose} onBack={onBack} />;
}

/**
 * The issues that need your decision, as one sheet: Home's "See them" opens it in place, and
 * Health opens the same sheet from its address (`remedy=decision`). Picking one opens its issue.
 */
export function DecisionsSheet({ open, onClose, onPick }: { open: boolean; onClose: () => void; onPick: (id: string) => void }) {
  const { overview, hints, ctx } = useRemedyContext();
  const section = byRemedy(overview.data?.issues ?? [], hints, ctx).find((s) => s.remedy === "decision");
  const issues = section?.groups.flatMap((g) => g.issues) ?? [];
  const r = REMEDY.decision;
  return (
    <DetailSheet open={open} onClose={onClose} kind="Issues" link={false} title={r.title} description={`${counted(issues.length, "issue")}. ${r.does}`}>
      {issues.length === 0 ? (
        <p className="type-support px-4 py-3">Nothing needs your decision.</p>
      ) : (
        <ul className="divide-y" aria-label={r.title}>
          {issues.map((i) => (
            <li key={i.id}>
              <button
                type="button"
                onClick={() => onPick(i.id)}
                className="grid w-full grid-cols-[20px_minmax(0,1fr)_auto] items-center gap-3 px-4 py-2.5 text-left outline-none hover:bg-state-hover focus-visible:bg-accent"
              >
                <SeverityIcon severity={i.severity} />
                <span className="min-w-0">
                  <span className="type-body-strong block truncate">{plain(i.summary)}</span>
                  <span className="type-meta block truncate font-mono text-muted-foreground">{issuePlace(i)}</span>
                </span>
                <span className="flex text-muted-foreground"><Icon name="chevron--right" /></span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </DetailSheet>
  );
}
