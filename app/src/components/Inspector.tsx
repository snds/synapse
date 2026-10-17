import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { toast } from "sonner";
import { Button, Icon, Spinner, cn } from "@unicron/ui";
import { Diff } from "@/components/Diff";
import { SeverityBadge } from "@/components/Status";
import { api, parseDiff, proposalQuery, type HealthIssue, type Project, type SavedProposal } from "@/lib/engine";

function Field({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className="flex flex-col gap-1">
      <dt className="text-[11px] font-medium uppercase tracking-wide text-muted-foreground">{label}</dt>
      <dd className="text-sm">{children}</dd>
    </div>
  );
}

/** A baton's fields in the order the workspace writes them (D57), then any others. */
const BATON_ORDER: [string, string][] = [
  ["tldr", "In short"],
  ["current_focus", "Focus"],
  ["next_action", "Next action"],
  ["last_action", "Last action"],
  ["open_decisions", "Open decisions"],
  ["blocked_on", "Blocked on"],
  ["working_set", "Working set"],
  ["in_flight", "In flight"],
];

/** When a baton last changed, as a date in the device's locale. */
export function changedOn(seconds: number): string {
  return new Date(seconds * 1000).toLocaleDateString(undefined, { year: "numeric", month: "short", day: "numeric" });
}

export function ProjectInspector({ project }: { project: Project }) {
  const known = new Set(BATON_ORDER.map(([k]) => k));
  const rest = Object.keys(project.fields).filter((k) => !known.has(k));
  return (
    <div className="flex flex-col gap-5 p-4">
      <div>
        <p className="text-base font-semibold">{project.title}</p>
        <p className="text-xs text-muted-foreground">
          Baton changed <span className="tabular-nums">{changedOn(project.modified)}</span>
        </p>
      </div>
      <dl className="flex flex-col gap-4">
        {BATON_ORDER.filter(([k]) => project.fields[k]).map(([k, label]) => (
          <Field key={k} label={label}>
            <span className="selectable whitespace-pre-wrap">{project.fields[k]}</span>
          </Field>
        ))}
        {rest.map((k) => (
          <Field key={k} label={k.replaceAll("_", " ")}>
            <span className="selectable whitespace-pre-wrap">{project.fields[k]}</span>
          </Field>
        ))}
      </dl>
      <p className="font-mono text-[11px] text-muted-foreground break-all">{project.path}</p>
      <div className="flex gap-2">
        <Button
          size="sm"
          variant="ghost"
          disabled={!project.fields.next_action}
          onClick={() => {
            void navigator.clipboard.writeText(project.fields.next_action ?? "");
            toast.success("Next action copied");
          }}
        >
          <Icon name="content_copy" /> Copy next action
        </Button>
      </div>
    </div>
  );
}

/**
 * A waiting fix: what it changes as a diff, then Accept or Reject (D84). Accepting writes through
 * the service's writer (compare and swap); undo stays available.
 */
export function ProposalInspector({ proposal }: { proposal: SavedProposal }) {
  const queries = useQueryClient();
  const detail = useQuery(proposalQuery(proposal.id));
  const act = useMutation({
    mutationFn: (method: "apply" | "dismiss" | "undo") => api<SavedProposal>(method, { id: proposal.id }),
    onSuccess: (saved, method) => {
      toast.success(method === "apply" ? "Applied. Undo is here if you need it." : method === "undo" ? "Put back as it was." : "Rejected. It won't be offered again.");
      for (const key of ["proposals", "proposal", "overview"]) void queries.invalidateQueries({ queryKey: [key] });
      return saved;
    },
    onError: (e) => toast.error(String(e)),
  });
  return (
    <div className="flex flex-col gap-5 p-4">
      <div className="flex flex-col gap-1">
        <p className="text-base font-semibold leading-snug">{proposal.title}</p>
        <p className="text-xs text-muted-foreground">{proposal.why}</p>
      </div>
      <dl className="flex flex-col gap-4">
        <Field label={proposal.files.length === 1 ? "File" : `Files (${proposal.files.length})`}>
          <ul className="selectable flex flex-col gap-0.5 font-mono text-xs break-all">
            {proposal.files.map((f) => <li key={f}>{f}</li>)}
          </ul>
        </Field>
        <Field label="State">
          <span className="capitalize">{proposal.state}</span>
        </Field>
      </dl>
      <div className="flex flex-col gap-2">
        <p className="text-[11px] font-medium uppercase tracking-wide text-muted-foreground">The change</p>
        {detail.isPending ? (
          <p className="flex items-center gap-2 text-sm text-muted-foreground"><Spinner /> Reading the proposal…</p>
        ) : detail.isError ? (
          <p className="text-sm text-danger-text">{String(detail.error)}</p>
        ) : (
          <Diff lines={parseDiff(detail.data.diff ?? "")} />
        )}
      </div>
      <div className="flex gap-2">
        {proposal.state === "proposed" && (
          <>
            <Button size="sm" disabled={act.isPending} onClick={() => act.mutate("apply")}>
              <Icon name="check" /> Accept
            </Button>
            <Button size="sm" variant="outline" disabled={act.isPending} onClick={() => act.mutate("dismiss")}>
              Reject
            </Button>
          </>
        )}
        {proposal.state === "applied" && (
          <Button size="sm" variant="outline" disabled={act.isPending} onClick={() => act.mutate("undo")}>
            <Icon name="undo" /> Undo
          </Button>
        )}
      </div>
    </div>
  );
}

/** An agent's proposed fix always looks the same: the diff, then Accept or Reject (D84). */
export function IssueInspector({ issue }: { issue: HealthIssue }) {
  const diff = issue.proposal;
  return (
    <div className="flex flex-col gap-5 p-4">
      <div className="flex flex-col gap-2">
        <SeverityBadge severity={issue.severity} className="self-start" />
        <p className="text-base font-semibold leading-snug">{issue.summary}</p>
        <p className="font-mono text-[11px] text-muted-foreground">{issue.check}</p>
      </div>
      <dl className="flex flex-col gap-4">
        <Field label={issue.count === 1 ? "File" : `Files (${issue.count.toLocaleString()})`}>
          <ul className="selectable flex flex-col gap-0.5 font-mono text-xs break-all">
            {issue.nodes.map((n) => <li key={n}>{n}</li>)}
          </ul>
          {issue.count > issue.nodes.length && (
            <span className="mt-1 block text-xs text-muted-foreground">
              and {(issue.count - issue.nodes.length).toLocaleString()} more
            </span>
          )}
        </Field>
        <Field label="Fix">{issue.fix}</Field>
      </dl>
      {diff ? (
        <div className="flex flex-col gap-2">
          <p className="text-[11px] font-medium uppercase tracking-wide text-muted-foreground">Proposed change</p>
          <div className="overflow-hidden rounded-md border">
            <p className="truncate border-b bg-muted px-3 py-1.5 font-mono text-[11px] text-muted-foreground">{diff.file}</p>
            <pre className="selectable overflow-x-auto py-1 font-mono text-xs leading-5">
              {diff.lines.map((l, n) => (
                <div
                  key={n}
                  className={cn(
                    "px-3",
                    l.kind === "add" && "bg-success-surface text-success-text",
                    l.kind === "remove" && "bg-danger-surface text-danger-text",
                  )}
                >
                  <span aria-hidden className="mr-2 inline-block w-2 select-none opacity-70">
                    {l.kind === "add" ? "+" : l.kind === "remove" ? "−" : " "}
                  </span>
                  <span className="sr-only">{l.kind === "add" ? "Added: " : l.kind === "remove" ? "Removed: " : ""}</span>
                  {l.text}
                </div>
              ))}
            </pre>
          </div>
          <div className="flex gap-2">
            <Button size="sm" onClick={() => toast.success("Applied the change. Undo is in History.")}>
              <Icon className="size-4" name="check" /> Accept
            </Button>
            <Button size="sm" variant="outline" onClick={() => toast("Proposal rejected")}>
              Reject
            </Button>
          </div>
        </div>
      ) : (
        <Button size="sm" variant="outline" className="self-start" onClick={() => toast("An agent job will draft this fix for review")}>
          <Icon className="size-4" name="smart_toy" /> Ask an agent to propose a fix
        </Button>
      )}
    </div>
  );
}
