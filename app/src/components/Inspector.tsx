import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { toast } from "@unicron/ui";
import { Button, buttonVariants, Icon, Spinner, cn } from "@unicron/ui";
import { CopyLink, DetailSheet, Fact, MoreList, SheetSection } from "@/components/DetailSheet";
import { Diff } from "@/components/Diff";
import { SeverityBadge } from "@/components/Status";
import { AgentFix, DraftAutomatic, useRemedyContext, useReview } from "@/components/Remedies";
import { Rich } from "@/components/Rich";
import { api, fileQuery, parseDiff, proposalQuery, type HealthIssue, type Project, type SavedProposal } from "@/lib/engine";
import { fieldItem, fieldLine } from "@/lib/links";
import { REMEDY, remedyOf, whyNotAgent, type Remedy } from "@/lib/remedy";
import { says } from "@/lib/resume";

/** When a baton last changed, as a date in the device's locale. */
export function changedOn(seconds: number): string {
  return new Date(seconds * 1000).toLocaleDateString(undefined, { year: "numeric", month: "short", day: "numeric" });
}

/** A workspace file, opened in the Library. Paths can be long with no spaces, so they break anywhere. */
export function FileLink({ path }: { path: string }) {
  return (
    <Link to="/library" search={{ file: path }} className="block font-mono text-xs break-all text-primary-text underline-offset-2 hover:underline focus-visible:underline outline-none">
      {path}
    </Link>
  );
}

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

/** What a check's fix kind means, in words. */
const FIX_KIND: Record<string, string> = {
  mechanical: "Mechanical: the app can draft it as a diff for you to accept.",
  edit: "An edit: it needs a person or an agent to decide the wording.",
  move: "A move: a file or folder belongs somewhere else.",
};

/** An issue's remedy, why no agent drafts it when none does, and the proposal it waits in. */
function useRemedy(i?: HealthIssue): { remedy?: Remedy; why?: string; waitingId?: string } {
  const { hints, waiting, ctx } = useRemedyContext();
  if (!i) return {};
  const remedy = remedyOf(i, hints, ctx);
  return {
    remedy,
    why: remedy === "decision" && i.fix_kind === "edit" ? whyNotAgent(i, hints, ctx) : undefined,
    waitingId: waiting.find((p) => i.nodes.some((n) => p.files.includes(n)))?.id,
  };
}

/**
 * What you can do about an issue, at the sheet's foot (F20–F22): review the fix already drafted,
 * have the app draft it, ask an agent to, or open the file to decide yourself.
 */
function IssueActions({ issue: i }: { issue: HealthIssue }) {
  const { remedy, waitingId } = useRemedy(i);
  const review = useReview();
  const file = i.nodes[0];
  const open = file && /\.[a-z0-9]+$/i.test(file) && (
    <Link to="/library" search={{ file }} className={cn(buttonVariants({ variant: remedy === "decision" ? "default" : "outline" }))}>
      <Icon name="edit" /> Open the file
    </Link>
  );
  if (remedy === "waiting")
    return (
      <>
        <Button onClick={() => review(waitingId)}><Icon name="test-tool" /> Review the drafted fix</Button>
        {open}
      </>
    );
  if (remedy === "automatic") return <><DraftAutomatic checks={[i.check]} label="Draft the fix" />{open}</>;
  if (remedy === "agent") return <><AgentFix scope={{ checks: [i.check], paths: i.nodes }} label="Draft a fix" /><CopyPrompt id={i.id} variant="outline" />{open}</>;
  // Your decision (D193): hand it to an agent, whose fix Synapse checks before you see it (D194),
  // or fix it yourself in the file.
  if ((remedy === "decision" || remedy === "upkeep") && i.fix_kind === "edit" && i.count === 1) return <><CopyPrompt id={i.id} variant="default" />{open && <OpenAsOutline file={file} />}</>;
  return open || null;
}

/** The issue as a prompt for any agent (D194), on the clipboard, with a two-second mark. */
function CopyPrompt({ id, variant }: { id: string; variant: "default" | "outline" }) {
  const [copied, setCopied] = useState(false);
  const copy = async () => {
    try {
      const { prompt } = await api<{ prompt: string }>("issue_prompt", { id });
      await navigator.clipboard.writeText(prompt);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 2000);
      toast.success("Copied. Paste it into your agent; the fix it hands back comes here for review.");
    } catch (e) {
      toast.error(`Couldn't copy the prompt: ${String(e)}`);
    }
  };
  return (
    <Button variant={variant} onClick={() => void copy()}>
      <Icon name={copied ? "checkmark" : "bot"} /> {copied ? "Copied" : "Hand to an agent"}
    </Button>
  );
}

function OpenAsOutline({ file }: { file: string }) {
  return (
    <Link to="/library" search={{ file }} className={cn(buttonVariants({ variant: "outline" }))}>
      <Icon name="edit" /> Fix it myself
    </Link>
  );
}

/** What happens when you act on an issue, in a line under its fix. */
function RemedyNote({ issue }: { issue: HealthIssue }) {
  const { remedy, why } = useRemedy(issue);
  if (!remedy) return null;
  return (
    <p className="type-support flex items-start gap-2 rounded-md bg-accent px-3 py-2">
      <span className="mt-0.5 flex"><Icon name={REMEDY[remedy].icon} /></span>
      <span>
        <span className="font-medium text-foreground">{REMEDY[remedy].title}.</span> {REMEDY[remedy].does}
        {why && remedy !== "decision" && ` Claude isn't asked to draft it: ${why}.`}
        {why && remedy === "decision" && ` Claude doesn't draft it here because ${why}; an agent you hand it to can see more, and Synapse checks its fix.`}
      </span>
    </p>
  );
}

/** An issue: what's wrong, every file it covers, how to fix it, and the check that found it. */
export function IssueDetails({ issue, onClose, onBack }: { issue?: HealthIssue; onClose: () => void; onBack?: () => void }) {
  const i = issue;
  const more = i ? i.count - i.nodes.length : 0;
  return (
    <DetailSheet
      open={!!i}
      onClose={onClose}
      onBack={onBack}
      wide={!!i?.proposal}
      kind="Issue"
      webPath={i?.nodes[0]}
      badge={i && <SeverityBadge severity={i.severity} className="self-start" />}
      title={i?.summary}
      description={i && <span className="font-mono text-xs">{i.check}</span>}
      actions={i && <IssueActions issue={i} />}
    >
      {i && (
        <>
          {i.summary.length > 140 && (
            <SheetSection title="What's wrong" defaultOpen>
              <p className="type-body whitespace-pre-wrap"><Rich text={i.summary} /></p>
            </SheetSection>
          )}
          <SheetSection title="How to fix it" defaultOpen>
            <p className="type-body"><Rich text={i.fix} /></p>
            <RemedyNote issue={i} />
            {i.proposal && (
              <Diff lines={[{ kind: "file", text: i.proposal.file }, ...i.proposal.lines.map((l) => ({ kind: l.kind, text: l.text }))]} />
            )}
          </SheetSection>
          <SheetSection title={i.count === 1 ? "File" : "Files"} count={i.count} defaultOpen>
            <MoreList items={i.nodes} render={(n) => <FileLink path={n} />} />
            {more > 0 && (
              <p className="text-xs text-muted-foreground">
                and <span className="tabular-nums">{more.toLocaleString()}</span> more. A grouped issue lists the first {i.nodes.length} as examples; the
                migration fixes them all at once (D88).
              </p>
            )}
          </SheetSection>
          <SheetSection title="About this check">
            <dl className="flex flex-col gap-4">
              <Fact label="Check"><span className="font-mono text-xs break-all">{i.check}</span></Fact>
              <Fact label="Category">{i.category}</Fact>
              <Fact label="Fix kind">{FIX_KIND[i.fix_kind] ?? i.fix_kind}</Fact>
            </dl>
          </SheetSection>
        </>
      )}
    </DetailSheet>
  );
}
