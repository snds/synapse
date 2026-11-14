import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { toast } from "@unicron/ui";
import { Button, Icon, Spinner } from "@unicron/ui";
import { CopyLink, DetailSheet, Fact, MoreList, SheetSection } from "@/components/DetailSheet";
import { FileLink } from "@/shared/format";
import { Diff } from "@/components/Diff";
import { Rich } from "@/components/Rich";
import { api, fileQuery, parseDiff, proposalQuery, type Project, type SavedProposal } from "@/lib/engine";
import { fieldItem, fieldLine } from "@/lib/links";
import { says } from "@/lib/resume";

/** A baton's fields in the order the workspace writes them (D57), then any others. */
export const BATON_ORDER: [string, string][] = [
  ["tldr", "In short"],
  ["current_focus", "Focus"],
  ["next_action", "Next action"],
  ["last_action", "Last action"],
  ["open_decisions", "Open decisions"],
  ["blocked_on", "Blocked on"],
  ["working_set", "Working set"],
  ["in_flight", "In flight"],
];

/**
 * A baton's fields as facts, known ones first. `linkable`: each field is an item a link lands on
 * (`item=next-action`, D107), with its own Copy link; the web form is the baton's line on GitHub.
 */
export function BatonFields({ project, only, skip, linkable }: { project: Project; only?: string[]; skip?: string[]; linkable?: boolean }) {
  const queries = useQueryClient();
  const lineOf = (key: string) => async () => {
    const text = (await queries.fetchQuery(fileQuery(project.path))).file?.text;
    return text ? fieldLine(text, key) : undefined;
  };
  const known = new Set(BATON_ORDER.map(([k]) => k));
  const rest = Object.keys(project.fields).filter((k) => !known.has(k));
  // A field that says nothing ("None", "nothing", "n/a") isn't shown.
  const pairs: [string, string][] = [...BATON_ORDER, ...rest.map((k): [string, string] => [k, k.replaceAll("_", " ")])].filter(
    ([k]) => says(project.fields[k]) && (!only || only.includes(k)) && !skip?.includes(k),
  );
  return (
    <dl className="flex flex-col gap-4">
      {pairs.map(([k, label]) => (
        <Fact
          key={k}
          label={label}
          item={linkable ? fieldItem(k) : undefined}
          action={linkable && <CopyLink path={project.path} line={lineOf(k)} extra={{ project: project.path, item: fieldItem(k) }} label={`Copy a link to “${label}”`} />}
        >
          <Rich text={project.fields[k]} className="type-body type-measure block whitespace-pre-wrap" />
        </Fact>
      ))}
    </dl>
  );
}

/**
 * A waiting fix: the change as a diff, then Accept or Reject (D84). Accepting writes through the
 * service's writer (compare and swap); undo stays available.
 */
export function ProposalDetails({ proposal, onClose }: { proposal?: SavedProposal; onClose: () => void }) {
  const queries = useQueryClient();
  const detail = useQuery({ ...proposalQuery(proposal?.id ?? ""), enabled: !!proposal });
  const act = useMutation({
    mutationFn: (method: "apply" | "dismiss" | "undo") => api<SavedProposal>(method, { id: proposal!.id }),
    onSuccess: (_saved, method) => {
      toast.success(method === "apply" ? "Applied. Undo is here if you need it." : method === "undo" ? "Put back as it was." : "Rejected. It won't be offered again.");
      for (const key of ["proposals", "proposal", "overview"]) void queries.invalidateQueries({ queryKey: [key] });
    },
    onError: (e) => toast.error(String(e)),
  });
  const p = proposal;
  return (
    <DetailSheet
      open={!!p}
      onClose={onClose}
      wide
      kind="Fix"
      webPath={p?.files[0]}
      title={p?.title}
      description={p?.why}
      actions={
        p?.state === "proposed" ? (
          <>
            <Button disabled={act.isPending} onClick={() => act.mutate("apply")}>
              <Icon name="checkmark" /> Accept
            </Button>
            <Button variant="outline" disabled={act.isPending} onClick={() => act.mutate("dismiss")}>
              Reject
            </Button>
          </>
        ) : p?.state === "applied" ? (
          <Button variant="outline" disabled={act.isPending} onClick={() => act.mutate("undo")}>
            <Icon name="undo" /> Undo
          </Button>
        ) : undefined
      }
    >
      {p && (
        <>
          {p.title.length > 140 && (
            <SheetSection title="What it does" defaultOpen>
              <p className="text-sm whitespace-pre-wrap">{p.title}</p>
            </SheetSection>
          )}
          {detail.data?.context?.needed && (
            <SheetSection title="What to weigh" defaultOpen>
              <p className="text-sm text-muted-foreground">{detail.data.context.reason}</p>
              {detail.data.context.parts.map((part) => (
                <div key={part.title} className="mt-3">
                  <p className="text-sm font-medium">{part.title}</p>
                  <ul className="mt-1 list-disc pl-5 text-sm">
                    {part.items.map((item) => (
                      <li key={item}>{item}</li>
                    ))}
                  </ul>
                </div>
              ))}
            </SheetSection>
          )}
          <SheetSection title="The change" defaultOpen>
            {detail.data?.context && !detail.data.context.needed && (
              <p className="mb-2 text-sm text-muted-foreground">{detail.data.context.reason}</p>
            )}
            {detail.isPending ? (
              <p className="flex items-center gap-2 text-sm text-muted-foreground"><Spinner /> Reading the proposal…</p>
            ) : detail.isError ? (
              <p className="text-sm text-danger-text">{String(detail.error)}</p>
            ) : (
              <Diff lines={parseDiff(detail.data.diff ?? "")} />
            )}
          </SheetSection>
          <SheetSection title={p.files.length === 1 ? "File" : "Files"} count={p.files.length} defaultOpen={p.files.length <= 3}>
            <MoreList items={p.files} render={(f) => <FileLink path={f} />} />
          </SheetSection>
          <SheetSection title="About this fix">
            <dl className="flex flex-col gap-4">
              <Fact label="State">{p.state === "proposed" ? "Waiting for you" : p.state === "superseded" ? "Replaced: the note changed after this fix was drafted, so a fresh one was made" : p.state[0].toUpperCase() + p.state.slice(1)}</Fact>
              <Fact label="Drafted">{new Date(p.created).toLocaleString()}</Fact>
              <Fact label="Proposal">
                <span className="font-mono text-xs break-all">{p.id}</span>
              </Fact>
            </dl>
          </SheetSection>
        </>
      )}
    </DetailSheet>
  );
}
