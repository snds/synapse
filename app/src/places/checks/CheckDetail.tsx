// One check, open beside the list (Sean's design decision 2, option A, 2027-01-01): how serious it
// is, what it is in plain words, then what you can do about it, one row each: fix it, settle it, hand
// it over as a request, or leave it for now. Then its files. The engine's own words, the check's name
// and the suggested fix are behind Details.
// The same content stands in Checks' detail column and, from another section, in a peek.
import { useEffect, useState, type ReactNode } from "react";
import brand from "@brand/brand.json";
import { AdaptiveMenuItem, Button, Collapsible, CollapsibleContent, CollapsibleTrigger, DiffBlock, DropdownMenuItem, FieldRow, FieldRowValue, ListRow, SectionHeader, TruncatedText, useAppFrame, type DiffLine } from "@unicron/ui";
import { AgentFixStatus, useFixProgress, useRemedyContext, useReview } from "@/components/Remedies";
import { Rich } from "@/components/Rich";
import { arrive } from "@/lib/arrive";
import type { HealthIssue } from "@/lib/engine";
import { requestText, requestUrl } from "@/lib/hand-over";
import { groupLine, groupTitle, leftUntil, whyNotAgent } from "@/lib/remedy";
import { plain } from "@/lib/rich";
import { DetailActions, DetailColumn, useCopyItemLink, type DetailAction } from "@/shared/list-detail";
import { Peek, useOpenPeek } from "@/shared/peek";
import { useOpenWarpcore, useWarpcoreUrl } from "@/shared/DraftInWarpcore";
import { SeverityMark } from "@/shared/severity";
import { SEVERITY_MARK, type Severity } from "@/shared/severity-marks";
import { hrefTo } from "@/shell/nav";
import { EDITORS, useEditors } from "@/lib/editors";
import { EditorBlock, EditorFiles, useEditorActions } from "./EditorChanges";
import { useCopyPrompt, useCostCheck, useDraftFixes } from "./actions";
import { dayWords } from "./days";
import { useDecide } from "./Decide";
import { useLeaveDialog } from "./Leave";
import { canDecide, filesOf, fixKind, isFile, shared, count3, type Row } from "./model";

/** How many files show before "Show all". */
const FIRST = 5;
/** The most files drawn at once; more come by the same number. */
const PAGE = 100;

/** How serious it is: the mark and its word, over the title. */
function SeverityLine({ severity }: { severity: Severity }) {
  return <span className="inline-flex items-center gap-2"><SeverityMark severity={severity} />{SEVERITY_MARK[severity].word}</span>;
}

/** One thing you can do: its name, one line on what happens, and its button. */
type Doing = { title: string; line?: string; action: DetailAction };

function Doings({ list }: { list: Doing[] }) {
  return (
    <ul aria-label="What you can do" className="flex flex-col divide-y divide-line-rule border-y border-line-rule">
      {list.map(({ title, line, action: a }, n) => {
        const variant = n === 0 && list.length > 1 ? "default" : "secondary";
        return (
          <ListRow
            key={title}
            render={<li />}
            title={title}
            detail={line}
            action={
              a.href ? (
                <Button variant={variant} nativeButton={false} render={<a href={a.href} />}>{a.label}</Button>
              ) : (
                <Button variant={variant} loading={a.loading} onClick={a.onSelect}>{a.label}</Button>
              )
            }
          />
        );
      })}
    </ul>
  );
}

/** A check's files, each opening its note as a peek: the first few, then all of them. */
function Files({ paths, more }: { paths: string[]; more: number }) {
  const [shown, setShown] = useState(FIRST);
  const peek = useOpenPeek();
  const total = paths.length + more;
  const rest = paths.length - shown;
  return (
    <section className="flex flex-col">
      <SectionHeader
        title="Files"
        count={total}
        action={rest > 0 ? <Button variant="ghost" size="sm" onClick={() => setShown(shown + PAGE)}>{rest > PAGE ? `Show ${PAGE} more` : more > 0 ? "Show more" : `Show all ${count3(total)}`}</Button> : undefined}
      />
      <ul aria-label="Files" className="flex flex-col">
        {paths.slice(0, shown).map((p) => (
          <ListRow
            key={p}
            render={<li />}
            size="compact"
            title={<span className="font-mono">{p}</span>}
            action={isFile(p) ? <Button variant="ghost" size="sm" aria-label={`Open ${p}`} onClick={() => peek("file", p)}>Open</Button> : undefined}
          />
        ))}
      </ul>
      {/* The engine names only the first files of a very large problem. */}
      {more > 0 && rest <= 0 && <p className="type-caption pt-3 text-text-label">{`And ${more.toLocaleString("en-US")} more`}</p>}
    </section>
  );
}

/** The change the app has already worked out for an issue, as a diff. */
function Drafted({ issue }: { issue: HealthIssue }) {
  if (!issue.proposal) return null;
  const lines: DiffLine[] = issue.proposal.lines.map((l) => ({ kind: l.kind === "add" ? "added" : l.kind === "remove" ? "removed" : "context", text: l.text }));
  return <DiffBlock path={issue.proposal.file} state="modified" lines={lines} />;
}

/** One problem of a check that holds several: its file, what is wrong there, and its own action. */
function IssueRow({ row, issue, onPrompt, onDecide }: { row: Row<HealthIssue>; issue: HealthIssue; onPrompt: (id: string) => void; onDecide: (id: string) => void }) {
  const frame = useAppFrame();
  const peek = useOpenPeek();
  const cost = useCostCheck({ checks: [issue.check], paths: issue.nodes });
  const running = !!useFixProgress().job;
  const file = issue.nodes[0];
  const copyLink = useCopyItemLink({ to: "/health", search: { issue: issue.id }, webPath: isFile(file) ? file : undefined });
  const prompt = issue.fix_kind === "edit" && issue.count === 1;
  // An agent drafts this issue's files alone (the cost check, scoped); a decision is made here, or
  // copied as a prompt when it can't be.
  const decide = row.remedy === "decision" && canDecide(issue);
  const action =
    row.remedy === "agent" && !running ? { label: "Fix", run: cost.open }
    : decide ? { label: "Choose", run: () => onDecide(issue.id) }
    : (row.remedy === "decision" || row.remedy === "upkeep") && prompt ? { label: "Copy request", run: () => onPrompt(issue.id) }
    : null;
  return (
    <>
      <ListRow
        render={<li />}
        size="compact"
        data-item={issue.id}
        title={<TruncatedText lines={2} className="font-mono">{file ?? issue.check}</TruncatedText>}
        detail={plain(issue.summary)}
        action={action && !frame.phone ? <Button variant="ghost" size="sm" aria-label={`${action.label}: ${file}`} onClick={action.run}>{action.label}</Button> : undefined}
        menu={
          <>
            {action && frame.phone && <DropdownMenuItem onClick={action.run}>{action.label}</DropdownMenuItem>}
            {decide && prompt && <DropdownMenuItem onClick={() => onPrompt(issue.id)}>Copy request</DropdownMenuItem>}
            {isFile(file) && <DropdownMenuItem onClick={() => peek("file", file)}>Open file</DropdownMenuItem>}
            <DropdownMenuItem onClick={copyLink}>Copy link</DropdownMenuItem>
          </>
        }
      />
      {row.remedy === "agent" && cost.slot}
    </>
  );
}

/** What editors changed on their own: one editor with its answers in the column's row, or each with its own. */
function EditorsDetail({ row, as }: { row: Row<HealthIssue>; as: "column" | "peek" }) {
  const frame = useAppFrame();
  const { data } = useEditors();
  const changes = data?.changes ?? [];
  const one = changes.length === 1 ? changes[0] : undefined;
  const actions = useEditorActions(one);
  const title = groupTitle(row.group);
  const overline = <SeverityLine severity={row.group.worst} />;
  const body = (
    <div className="selectable flex flex-col gap-8">
      {one ? <EditorFiles change={one} /> : changes.map((c) => <EditorBlock key={c.editor} change={c} />)}
      {actions.slot}
    </div>
  );
  if (as === "peek")
    return (
      <Peek title={title} overline={overline}>
        {body}
        {one && <div className="flex flex-wrap items-center gap-3 pt-6">{actions.row}</div>}
      </Peek>
    );
  return (
    <DetailColumn
      overline={overline}
      title={title}
      link={{ to: "/health", search: { check: row.key } }}
      actions={frame.phone ? undefined : actions.row}
      primary={frame.phone ? actions.primary : undefined}
      secondary={frame.phone ? actions.secondary : undefined}
    >
      {body}
    </DetailColumn>
  );
}

/** One fact behind Details. */
function Fact({ label, children }: { label: string; children: ReactNode }) {
  const frame = useAppFrame();
  return (
    <FieldRow size={frame.phone ? "stacked" : "default"} label={label}>
      <FieldRowValue truncate="wrap">{children}</FieldRowValue>
    </FieldRow>
  );
}

export function CheckDetail(props: Parameters<typeof AnyCheckDetail>[0]) {
  return props.row.group.check === EDITORS ? <EditorsDetail row={props.row} as={props.as} /> : <AnyCheckDetail {...props} />;
}

function AnyCheckDetail({ row, issue, as, onLeft }: {
  row: Row<HealthIssue>;
  /** The issue a link named: its row is scrolled to and ringed (D107). */
  issue?: string;
  /** Where it stands: Checks' detail column, or a peek over another section. */
  as: "column" | "peek";
  /** It was left for later, so it's no longer in the list beside it. */
  onLeft?: () => void;
}) {
  const frame = useAppFrame();
  const { hints, waiting, ctx } = useRemedyContext();
  const warpcore = useWarpcoreUrl();
  const openWarpcore = useOpenWarpcore();
  const review = useReview();
  const peek = useOpenPeek();
  const draft = useDraftFixes();
  const prompt = useCopyPrompt();
  const decide = useDecide();
  const running = !!useFixProgress().job;
  const g = row.group;
  const first = g.issues[0];
  const single = g.issues.length === 1;
  const cost = useCostCheck({ checks: [g.check] });
  const leave = useLeaveDialog(g.issues.map((i) => i.id), onLeft);

  // A link to an issue lands on its row here, once the rows are drawn.
  useEffect(() => {
    if (issue && !single) arrive(issue);
  }, [issue, single, g.check]);

  const title = groupTitle(g);
  const { paths, more } = filesOf(g);
  const file = paths[0];
  const kind = shared(g.issues, "fix_kind");
  const fix = shared(g.issues, "fix");
  const why = (row.remedy === "decision" || row.remedy === "upkeep") && kind === "edit" ? g.issues.map((i) => whyNotAgent(i, hints, ctx)).find(Boolean) : undefined;
  const waitingId = waiting.find((p) => g.issues.some((i) => i.nodes.some((n) => p.files.includes(n))))?.id;
  // One issue that is an edit to one file goes with how to hand its fix back (D194).
  const canPrompt = single && first.fix_kind === "edit" && first.count === 1;
  const words = groupLine(g, true);

  // The request, for an agent of your choosing: Synapse starts none for it. It waits in a new
  // Warpcore chat where Warpcore is on this computer, and can always be copied.
  const ask = { title, why: words, fix: fix && plain(fix), files: paths, more };
  const inWarpcore = warpcore ? requestUrl(warpcore, ask, brand.name) : null;
  const copyRequest: DetailAction = {
    label: prompt.copied ? "Copied" : "Copy request",
    icon: prompt.copied ? "checkmark" : "copy",
    onSelect: () => (canPrompt ? prompt.copy(first.id) : prompt.copyText(requestText(ask))),
  };
  const handOver: Doing = inWarpcore
    ? { title: "Have an agent plan it", line: "The request waits in a new chat until you send it.", action: { label: "Open in Warpcore", icon: "launch", onSelect: () => openWarpcore(inWarpcore) } }
    : { title: "Have an agent plan it", line: "Paste the request into your agent.", action: copyRequest };

  const doings: Doing[] = [];
  const openFile: DetailAction | null = isFile(file) && paths.length === 1 ? { label: "Open file", icon: "document", href: hrefTo("/library", { file }) } : null;
  if (row.remedy === "waiting") doings.push({ title: "A fix is ready", line: "Nothing changes until you approve it.", action: { label: "Review", icon: "test-tool", onSelect: () => review(waitingId) } });
  else if (row.remedy === "automatic") doings.push({ title: `Have ${brand.name} fix it`, line: "You approve the change first.", action: { label: "Fix", icon: "tools", loading: draft.isPending, onSelect: () => draft.mutate([g.check]) } });
  // While a run is going its progress stands in for the button, as before (D192).
  else if (row.remedy === "agent" && !running) doings.push({ title: "Have Claude Code fix it", line: "You approve the change first.", action: { label: "Fix", icon: "bot", onSelect: cost.open } });
  else if (row.remedy === "decision") {
    // Settled here when the app can make the change, in Library for a source's; else handed over.
    if (single && canDecide(first)) doings.push({ title: "Choose what to do", line: "You approve the change first.", action: { label: "Choose", icon: "direction--fork", onSelect: () => decide.open(first.id) } });
    else if (g.check.startsWith("sources.")) doings.push({ title: "Settle it in Library", action: { label: "Open Library", icon: "launch", href: hrefTo("/sources") } });
    doings.push(handOver);
  } else if (row.remedy === "left") {
    const day = g.issues.map((i) => leftUntil(i, hints)).filter((d) => !!d).sort()[0];
    doings.push({ title: day ? `Left until ${dayWords(day)}` : "Left for later", action: { label: "Bring back", icon: "undo", onSelect: leave.bringBack } });
  } else if (row.remedy === "upkeep" && canPrompt) doings.push(handOver);
  // Upkeep and the migration are looked after, so there is nothing to put off.
  const leavable = row.remedy === "decision" || row.remedy === "agent" || row.remedy === "automatic" || row.remedy === "waiting";
  if (leavable) doings.push({ title: "Leave it for now", line: "It stays out of this list until the date you pick.", action: { label: "Pick a date", icon: "calendar", onSelect: leave.open } });

  // A phone keeps its two float buttons: the first thing to do, and the rest in their menu.
  const phone = frame.phone ? doings.map((d) => d.action) : [];
  const extra = [...(doings.some((d) => d.action === copyRequest) || row.remedy === "left" || row.remedy === "migration" ? [] : [copyRequest]), ...(openFile ? [openFile] : [])];
  // Left alone, the one action of a list is no more than its second choice.
  const primary = phone.length > 1 ? phone[0] : undefined;
  const secondary = frame.phone ? [...(primary ? phone.slice(1) : phone), ...extra] : [];
  const caption = prompt.failed ?? (frame.phone && prompt.copied ? "Copied" : undefined);

  const overline = <SeverityLine severity={g.worst} />;

  const body = (
    <div className="selectable flex flex-col gap-8">
      {words && <p className="type-body type-measure">{words}</p>}
      {!frame.phone && doings.length > 0 && <Doings list={doings} />}
      {/* The change itself, when it's already worked out. */}
      {single && <Drafted issue={first} />}
      {single ? (
        <Files paths={paths} more={more} />
      ) : (
        <section className="flex flex-col">
          <SectionHeader title="Files" count={g.issues.length} />
          <ul aria-label="Files" className="flex flex-col">
            {g.issues.map((i) => (
              <IssueRow key={i.id} row={row} issue={i} onPrompt={prompt.copy} onDecide={decide.open} />
            ))}
          </ul>
        </section>
      )}
      <Collapsible>
        <CollapsibleTrigger render={<Button variant="ghost" size="sm" />}>Details</CollapsibleTrigger>
        <CollapsibleContent>
          <div className="flex flex-col pt-3">
            {single && <Fact label="Found"><Rich text={first.summary} /></Fact>}
            {fix && <Fact label="Suggested fix"><Rich text={fix} /></Fact>}
            {kind && <Fact label="Kind of fix">{fixKind(kind)}</Fact>}
            {why && <Fact label="Why no agent">{why[0].toUpperCase() + why.slice(1)}</Fact>}
            {row.remedy === "upkeep" && hints.upkeep?.[g.check] && <Fact label="What happens">{hints.upkeep[g.check][0].toUpperCase() + hints.upkeep[g.check].slice(1)}</Fact>}
            <Fact label="Check"><span className="font-mono">{g.check}</span></Fact>
          </div>
        </CollapsibleContent>
      </Collapsible>
      {/* A run's progress, then its one result line, where the fix was asked for (D192). */}
      {row.remedy === "agent" && <AgentFixStatus />}
      <span role="status" className="sr-only">{prompt.copied ? "Copied" : ""}</span>
      {row.remedy === "agent" && cost.slot}
      {decide.slot}
      {leave.slot}
    </div>
  );

  if (as === "peek")
    return (
      <Peek title={title} overline={overline} webPath={isFile(file) ? file : undefined}>
        {body}
        <DetailActions subject={title} primary={primary} secondary={secondary} caption={caption} />
      </Peek>
    );
  return (
    <DetailColumn
      overline={overline}
      title={title}
      link={{ to: "/health", search: { check: row.key }, webPath: isFile(file) ? file : undefined }}
      primary={primary}
      secondary={secondary}
      caption={caption}
      menu={
        <>
          {extra.includes(copyRequest) && <AdaptiveMenuItem icon="copy" onSelect={copyRequest.onSelect}>Copy request</AdaptiveMenuItem>}
          {isFile(file) && <AdaptiveMenuItem icon="document" onSelect={() => peek("file", file)}>Open file here</AdaptiveMenuItem>}
        </>
      }
    >
      {body}
    </DetailColumn>
  );
}
