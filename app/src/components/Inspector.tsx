import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Icon } from "@/components/ui/icon";
import { HealthLabel, SeverityBadge } from "@/components/Status";
import { cn } from "@/lib/utils";
import type { HealthIssue } from "@/lib/engine";
import type { Project } from "@/mock/data";

function Field({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className="flex flex-col gap-1">
      <dt className="text-[11px] font-medium uppercase tracking-wide text-muted-foreground">{label}</dt>
      <dd className="text-sm">{children}</dd>
    </div>
  );
}

export function ProjectInspector({ project }: { project: Project }) {
  return (
    <div className="flex flex-col gap-5 p-4">
      <div>
        <p className="text-base font-semibold">{project.name}</p>
        <HealthLabel health={project.health} />
      </div>
      <dl className="flex flex-col gap-4">
        <Field label="Focus">{project.focus}</Field>
        <Field label="Next action">{project.next}</Field>
        <Field label="Open decisions">
          {project.decisions.length ? (
            <ul className="list-disc pl-4">{project.decisions.map((d) => <li key={d}>{d}</li>)}</ul>
          ) : (
            <span className="text-muted-foreground">None</span>
          )}
        </Field>
        {project.blocked && <Field label="Blocked on">{project.blocked}</Field>}
        <Field label="Last update">
          <span className="tabular-nums">{project.updated}</span>
          <span className="block text-xs text-muted-foreground">{project.agent}</span>
        </Field>
      </dl>
      <div className="flex gap-2">
        <Button size="sm" variant="outline" onClick={() => toast("The baton opens in the Library")}>
          <Icon name="description" size={16} /> Open baton
        </Button>
        <Button size="sm" variant="ghost" onClick={() => toast.success("Next action copied")}>
          <Icon name="content_copy" size={16} /> Copy next action
        </Button>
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
              <Icon name="check" size={16} /> Accept
            </Button>
            <Button size="sm" variant="outline" onClick={() => toast("Proposal rejected")}>
              Reject
            </Button>
          </div>
        </div>
      ) : (
        <Button size="sm" variant="outline" className="self-start" onClick={() => toast("An agent job will draft this fix for review")}>
          <Icon name="smart_toy" size={16} /> Ask an agent to propose a fix
        </Button>
      )}
    </div>
  );
}
