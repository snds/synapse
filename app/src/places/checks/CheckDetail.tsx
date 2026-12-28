// One check, open (the briefs' Y-07, "The detail"): its head, its facts as field rows, the fix in
// one plain sentence, its issues when it holds more than one, and the action its remedy offers.
// The same content stands in Checks' detail column and, from another section, in a peek.
import { useEffect, useState } from "react";
import { AdaptiveMenuItem, Button, DiffBlock, DropdownMenuItem, FieldRow, FieldRowAction, FieldRowValue, ListRow, SectionHeader, TruncatedText, useAppFrame, type DiffLine } from "@unicron/ui";
import { AgentFixStatus, useFixProgress, useRemedyContext, useReview } from "@/components/Remedies";
import { Rich } from "@/components/Rich";
import { arrive } from "@/lib/arrive";
import { issuePlace, type HealthIssue } from "@/lib/engine";
import { counted, groupTitle, whyNotAgent } from "@/lib/remedy";
import { plain } from "@/lib/rich";
import { DetailActions, DetailColumn, useCopyItemLink, type DetailAction } from "@/shared/list-detail";
import { Peek, useOpenPeek } from "@/shared/peek";
import { SEVERITY_MARK } from "@/shared/severity-marks";
import { hrefTo } from "@/shell/nav";
import { EDITORS, useEditors } from "@/lib/editors";
import { EditorBlock, EditorFiles, useEditorActions } from "./EditorChanges";
import { PROMPT_CAPTION, useCopyPrompt, useCostCheck, useDraftFixes } from "./actions";
import { useDecide } from "./Decide";
import { canDecide, filesOf, fixKind, isFile, phoneWord, shared, count3, type Row } from "./model";

const PAGE = 20;

/** A check's files, 20 at a time, each opening its note as a peek. */
function Files({ paths, more }: { paths: string[]; more: number }) {
  const [shown, setShown] = useState(PAGE);
  const peek = useOpenPeek();
  const rest = paths.length - shown;
  return (
    <div className="flex flex-col">
      <ul aria-label="Files" className="flex flex-col">
        {paths.slice(0, shown).map((p, n) => (
          <li key={p}>
            <FieldRow label={count3(n + 1)} action={isFile(p) ? <FieldRowAction onClick={() => peek("file", p)}>Open</FieldRowAction> : undefined}>
              {p}
            </FieldRow>
          </li>
        ))}
      </ul>
      {rest > 0 && (
        <div className="pt-3">
          <Button variant="ghost" size="sm" onClick={() => setShown(shown + PAGE)}>
            {`Show ${Math.min(rest, PAGE)} more`}
          </Button>
        </div>
      )}
      {more > 0 && rest <= 0 && (
        <p className="type-caption pt-3 text-text-label">
          {`And ${more.toLocaleString()} more. A grouped issue lists the first ${paths.length} as examples.`}
        </p>
      )}
    </div>
  );
}

/** The change the app has already worked out for an issue, as a diff. */
function Drafted({ issue }: { issue: HealthIssue }) {
  if (!issue.proposal) return null;
  const lines: DiffLine[] = issue.proposal.lines.map((l) => ({ kind: l.kind === "add" ? "added" : l.kind === "remove" ? "removed" : "context", text: l.text }));
  return <DiffBlock path={issue.proposal.file} state="modified" lines={lines} />;
}

/** One issue of a check that holds several, with the action its remedy offers for it alone. */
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
    row.remedy === "agent" && !running ? { label: "Draft", run: cost.open }
    : decide ? { label: "Decide", run: () => onDecide(issue.id) }
    : (row.remedy === "decision" || row.remedy === "upkeep") && prompt ? { label: "Copy as prompt", run: () => onPrompt(issue.id) }
    : null;
  return (
    <>
      <ListRow
        render={<li />}
        size="compact"
        data-item={issue.id}
        title={<TruncatedText lines={2}>{plain(issue.summary)}</TruncatedText>}
        meta={issuePlace(issue)}
        metaStyle="plain"
        action={action && !frame.phone ? <Button variant="ghost" size="sm" onClick={action.run}>{action.label}</Button> : undefined}
        menu={
          <>
            {action && frame.phone && <DropdownMenuItem onClick={action.run}>{action.label}</DropdownMenuItem>}
            {decide && prompt && <DropdownMenuItem onClick={() => onPrompt(issue.id)}>Copy as prompt</DropdownMenuItem>}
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
  const overline = `${row.group.check} · ${SEVERITY_MARK[row.group.worst].word}`;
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
      overline={<span className="normal-case">{overline}</span>}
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

export function CheckDetail(props: Parameters<typeof AnyCheckDetail>[0]) {
  return props.row.group.check === EDITORS ? <EditorsDetail row={props.row} as={props.as} /> : <AnyCheckDetail {...props} />;
}

function AnyCheckDetail({ row, issue, as }: {
  row: Row<HealthIssue>;
  /** The issue a link named: its row is scrolled to and ringed (D107). */
  issue?: string;
  /** Where it stands: Checks' detail column, or a peek over another section. */
  as: "column" | "peek";
}) {
  const frame = useAppFrame();
  const { hints, waiting, ctx } = useRemedyContext();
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

  // A link to an issue lands on its row here, once the rows are drawn.
  useEffect(() => {
    if (issue && !single) arrive(issue);
  }, [issue, single, g.check]);

  const title = groupTitle(g);
  const { paths, more } = filesOf(g);
  const file = paths[0];
  const kind = shared(g.issues, "fix_kind");
  const category = shared(g.issues, "category");
  const fix = shared(g.issues, "fix");
  const why = (row.remedy === "decision" || row.remedy === "upkeep") && kind === "edit" ? g.issues.map((i) => whyNotAgent(i, hints, ctx)).find(Boolean) : undefined;
  const waitingId = waiting.find((p) => g.issues.some((i) => i.nodes.some((n) => p.files.includes(n))))?.id;
  // One issue that is an edit to one file can be handed to any agent as a prompt (D194).
  const canPrompt = single && first.fix_kind === "edit" && first.count === 1;

  const openFile: DetailAction | null = isFile(file) ? { label: "Open file", icon: "document", href: hrefTo("/library", { file }) } : null;
  const copyPrompt: DetailAction | null = canPrompt
    ? { label: prompt.copied ? "Copied" : "Copy as prompt", icon: prompt.copied ? "checkmark" : "copy", short: prompt.copied ? "Copied" : "Copy prompt", onSelect: () => prompt.copy(first.id) }
    : null;
  const word = phoneWord(row.remedy) ?? undefined;
  let primary: DetailAction | undefined;
  let secondary: DetailAction[] = [];
  let text: DetailAction[] = [];
  if (row.remedy === "waiting") {
    primary = { label: "Review fix", icon: "test-tool", short: word, onSelect: () => review(waitingId) };
    secondary = openFile ? [openFile] : [];
  } else if (row.remedy === "automatic") {
    primary = { label: "Draft fix", icon: "tools", short: word, loading: draft.isPending, onSelect: () => draft.mutate([g.check]) };
    secondary = openFile ? [openFile] : [];
  } else if (row.remedy === "agent") {
    // While a run is going its progress stands in for the button, as before (D192).
    primary = running ? undefined : { label: "Fix with Claude Code", icon: "bot", short: word, onSelect: cost.open };
    secondary = copyPrompt ? [copyPrompt] : [];
    text = openFile ? [openFile] : [];
  } else if (row.remedy === "decision") {
    // Yours to decide: no agent run is offered here (D193, D194). It's made here when the app can
    // make the change, in Sources for a source's; else the prompt goes to an agent of your choosing.
    const here: DetailAction | null =
      single && canDecide(first) ? { label: "Decide", icon: "direction--fork", onSelect: () => decide.open(first.id) }
      : g.check.startsWith("sources.") ? { label: "Open in Sources", icon: "launch", short: "Open Sources", href: hrefTo("/sources") }
      : null;
    primary = here ?? copyPrompt ?? undefined;
    secondary = [...(here && copyPrompt ? [copyPrompt] : []), ...(openFile ? [openFile] : [])];
  } else {
    // Upkeep and the migration are not yours to fix: reading only, and the prompt where an agent can be handed it.
    secondary = [...(copyPrompt ? [copyPrompt] : []), ...(openFile ? [openFile] : [])];
  }
  // On a phone "Copy as prompt" is in the bottom row or its menu, so its caption shows once it has copied.
  const caption = prompt.failed ?? (!copyPrompt ? undefined : !frame.phone ? PROMPT_CAPTION : prompt.copied ? `Copied. ${PROMPT_CAPTION}` : undefined);

  const overline = (
    <>
      <span className="normal-case">{g.check}</span>
      {category ? ` · ${category}` : ""} · {SEVERITY_MARK[g.worst].word}
    </>
  );

  const body = (
    <div className="selectable flex flex-col gap-8">
      {/* What is wrong, in the issue's own words, when the title is the check's. */}
      {single && plain(first.summary) !== title && (
        <p className="type-body type-measure">
          <Rich text={first.summary} />
        </p>
      )}
      <div className="flex flex-col">
        {paths.length === 1 ? (
          <FieldRow size={frame.phone ? "stacked" : "default"} label="File" action={isFile(file) ? <FieldRowAction onClick={() => peek("file", file)}>Open</FieldRowAction> : undefined}>
            {file}
          </FieldRow>
        ) : (
          <FieldRow size={frame.phone ? "stacked" : "default"} label="Files">{counted(g.files, "file")}</FieldRow>
        )}
        {kind && (
          <FieldRow size={frame.phone ? "stacked" : "default"} label="Fix kind">
            <FieldRowValue truncate="wrap">{fixKind(kind)}</FieldRowValue>
          </FieldRow>
        )}
        {why && (
          <FieldRow size={frame.phone ? "stacked" : "default"} label="Why no agent">
            <FieldRowValue truncate="wrap">{why[0].toUpperCase() + why.slice(1)}</FieldRowValue>
          </FieldRow>
        )}
      </div>
      {paths.length > 1 && <Files paths={paths} more={more} />}
      {fix && (
        <section aria-labelledby="suggested-fix" className="flex flex-col gap-2">
          <h2 id="suggested-fix" className="type-overline text-text-label">Suggested fix</h2>
          <p className="type-body type-measure">
            <Rich text={fix} />
          </p>
          {single && <Drafted issue={first} />}
        </section>
      )}
      {!single && (
        <section className="flex flex-col gap-3">
          <SectionHeader title="Issues" count={g.issues.length} />
          <ul aria-label="Issues" className="flex flex-col">
            {g.issues.map((i) => (
              <IssueRow key={i.id} row={row} issue={i} onPrompt={prompt.copy} onDecide={decide.open} />
            ))}
          </ul>
        </section>
      )}
      {/* A run's progress, then its one result line, where the fix was asked for (D192). */}
      {row.remedy === "agent" && <AgentFixStatus />}
      <span role="status" className="sr-only">{prompt.copied ? "Copied" : ""}</span>
      {row.remedy === "agent" && cost.slot}
      {decide.slot}
    </div>
  );

  if (as === "peek")
    return (
      <Peek title={title} overline={overline} webPath={isFile(file) ? file : undefined}>
        {body}
        <DetailActions subject={title} primary={primary} secondary={secondary} text={text} caption={caption} />
      </Peek>
    );
  return (
    <DetailColumn
      overline={overline}
      title={title}
      link={{ to: "/health", search: { check: row.key }, webPath: isFile(file) ? file : undefined }}
      primary={primary}
      secondary={secondary}
      text={text}
      caption={caption}
      menu={isFile(file) ? <AdaptiveMenuItem icon="document" onSelect={() => peek("file", file)}>Open file here</AdaptiveMenuItem> : undefined}
    >
      {body}
    </DetailColumn>
  );
}
