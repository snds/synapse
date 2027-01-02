// The note's parts (Y-12): what its flyouts hold (outline, properties, facts, checks) and its
// links. They lived in the Library's side panel until 2026-11; the note in Knowledge's detail
// column opens them as flyouts from the row of text buttons under its head, and on a phone as
// one sheet from the bottom row.
import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Button, Icon, Input, ListRow, NativeSelect, NativeSelectOption, SectionHeader, Skeleton, Spinner, Textarea } from "@unicron/ui";
import { type EditorHandle } from "@/components/Editor";
import { ImpactReview } from "@/components/ImpactReview";
import { SeverityBadge } from "@/components/Status";
import { factSlots, frontmatterBlock, outline, resolveLink } from "@/lib/doc";
import { type Entry, type Field, type FileAnswer, type Impact, api, backlinksQuery, proposalsQuery } from "@/lib/engine";

function valueAt(values: Record<string, unknown> | null | undefined, key: string): unknown {
  const [parent, child] = key.includes(".") ? key.split(".", 2) : [key, undefined];
  const v = values?.[parent];
  return child === undefined ? v : (v as Record<string, unknown> | undefined)?.[child];
}

function shown(v: unknown): string {
  if (v === undefined || v === null) return "";
  if (Array.isArray(v)) return v.map(String).join(", ");
  if (typeof v === "object") return JSON.stringify(v);
  return String(v);
}

/**
 * Frontmatter as a form built from the node's schema. A change rewrites only that key's lines in
 * the editor's text (D79), and the editor saves it as usual; the text is always there to edit.
 */
export function Properties({ answer, editor, text }: {
  answer: FileAnswer;
  editor: React.RefObject<EditorHandle | null>;
  text: string;
}) {
  const block = frontmatterBlock(text);
  const values = useQuery({
    queryKey: ["frontmatter-values", block],
    queryFn: () => api<{ values: Record<string, unknown> | null; error: string | null }>("frontmatter", { text: block }),
    enabled: block !== "",
    staleTime: Infinity,
  });
  const [failed, setFailed] = useState("");
  const ending = answer.file?.ending ?? "\n";
  const set = async (key: string, value: string | string[] | null) => {
    const ed = editor.current;
    if (!ed) return;
    try {
      const r = await api<{ text: string }>("frontmatter", { text: ed.text(), key, value, ending });
      ed.replace(r.text);
      setFailed("");
    } catch (e) {
      setFailed(`${key}: ${String(e)}`);
    }
  };
  const form = answer.form;
  const vals = values.data?.values ?? null;
  const known = new Set((form ?? []).map((f) => f.key.split(".")[0]));
  const others = Object.keys(vals ?? {}).filter((k) => !known.has(k));
  const id = answer.node?.id;

  if (!answer.file) return <p className="type-body text-text-label">This file can't be edited here.</p>;
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-col gap-0.5">
        <p className="type-ui-emphasis">{answer.node?.title ?? answer.file.path.split("/").pop()}</p>
        <p className="type-caption text-muted-foreground">
          {answer.node?.type ? `A ${answer.node.type}` : "Untyped"}
          {id && <> · <span className="font-mono">{id}</span></>}
        </p>
      </div>
      {values.data?.error && <p className="type-caption text-danger-text">The frontmatter doesn't parse: {values.data.error}. Edit it as text.</p>}
      {failed && <p className="type-caption text-danger-text">{failed}</p>}
      {!block && <p className="type-body text-muted-foreground">No frontmatter. {form ? "Setting a field adds it." : ""}</p>}
      {form ? (
        <div className="flex flex-col gap-3">
          {form.map((f) => (
            <FormField key={`${f.key}\u0000${shown(valueAt(vals, f.key))}`} field={f} value={valueAt(vals, f.key)} nodeId={id ?? null} onSet={set} />
          ))}
        </div>
      ) : (
        block && <p className="type-caption text-muted-foreground">This file's type has no schema, so its frontmatter is edited as text.</p>
      )}
      {others.length > 0 && (
        <div className="flex flex-col gap-1.5">
          <p className="type-overline text-muted-foreground">{form ? "Other fields (edit as text)" : "Fields"}</p>
          <dl className="flex flex-col gap-1 type-caption">
            {others.map((k) => (
              <div key={k} className="flex gap-2">
                <dt className="shrink-0 font-mono text-muted-foreground">{k}</dt>
                <dd className="selectable min-w-0 truncate">{shown(vals?.[k])}</dd>
              </div>
            ))}
          </dl>
        </div>
      )}
      <div>
        <Button variant="ghost" onClick={() => editor.current?.focusAt(0)}>
          <Icon name="code" /> Edit as text
        </Button>
      </div>
    </div>
  );
}

/** How many fact slots the text holds: the Facts button's count. */
export const factCount = (text: string) => factSlots(text).length;

/** The fact slots in the text, each with where it's used and a way to change it everywhere. */
export function Facts({ text, editor }: { text: string; editor: React.RefObject<EditorHandle | null> }) {
  const slots = useMemo(() => factSlots(text), [text]);
  const [open, setOpen] = useState<string | null>(null);
  if (slots.length === 0) return <p className="type-body text-text-label">No facts in this file.</p>;
  return (
    <div className="flex flex-col gap-2">
      <ul className="flex flex-col gap-2">
        {slots.map((s, n) => (
          <li key={n} className="flex flex-col gap-1">
            <div className="flex items-center gap-1">
              <button type="button" className="min-h-11 min-w-0 truncate text-left font-mono type-caption text-primary-text underline-offset-2 hover:underline" onClick={() => editor.current?.focusAt(s.from)}>
                {s.fact}
              </button>
              <span className="min-w-0 truncate type-caption text-muted-foreground">= {s.value}</span>
              <div className="flex-1" />
              <Button variant="ghost" aria-expanded={open === `${n}`} onClick={() => setOpen(open === `${n}` ? null : `${n}`)}>
                Where it's used
              </Button>
            </div>
            {open === `${n}` && <WhereUsed fact={s.fact} />}
          </li>
        ))}
      </ul>
    </div>
  );
}

/** One form field. It commits on Enter or when focus leaves; an empty optional field is removed. */
function FormField({ field, value, nodeId, onSet }: {
  field: Field;
  value: unknown;
  nodeId: string | null;
  onSet: (key: string, value: string | string[] | null) => Promise<void>;
}) {
  const current = shown(value);
  const [draft, setDraft] = useState(current);
  const [uses, setUses] = useState(false);
  const inputId = `field-${field.key}`;
  const commit = (next: string) => {
    if (next === current) return;
    const v = next.trim();
    if (field.kind === "list") void onSet(field.key, v ? v.split(",").map((s) => s.trim()).filter(Boolean) : null);
    else void onSet(field.key, v === "" && !field.required ? null : next);
  };
  const editable = !["flag", "number"].includes(field.kind) && !(typeof value === "object" && value !== null && !Array.isArray(value));
  return (
    <div className="flex flex-col gap-1">
      <div className="flex items-center gap-1">
        <label htmlFor={inputId} className="font-mono type-caption text-muted-foreground">
          {field.key}
          {field.required && <span aria-hidden> *</span>}
          {field.required && <span className="sr-only"> (required)</span>}
        </label>
        <div className="flex-1" />
        {nodeId && !field.key.includes(".") && current && (
          <Button variant="ghost" aria-expanded={uses} onClick={() => setUses(!uses)}>
            Where it's used
          </Button>
        )}
      </div>
      {!editable ? (
        <p className="selectable type-body">{current || <span className="text-muted-foreground">Not set</span>} <span className="type-caption text-muted-foreground">(edit as text)</span></p>
      ) : field.kind === "choice" ? (
        <NativeSelect id={inputId} value={current} onChange={(e) => commit(e.target.value)}>
          <NativeSelectOption value="">Not set</NativeSelectOption>
          {field.options.map((o) => <NativeSelectOption key={o} value={o}>{o}</NativeSelectOption>)}
          {current && !field.options.includes(current) && <NativeSelectOption value={current}>{current} (not allowed)</NativeSelectOption>}
        </NativeSelect>
      ) : field.kind === "long" ? (
        <Textarea id={inputId} rows={3} value={draft} onChange={(e) => setDraft(e.target.value)} onBlur={() => commit(draft)} />
      ) : (
        <Input
          id={inputId}
          value={draft}
          placeholder={field.kind === "list" || field.kind === "commas" ? "Separate with commas" : field.kind === "date" ? "YYYY-MM-DD" : undefined}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={() => commit(draft)}
          onKeyDown={(e) => {
            if (e.key === "Enter") commit(draft);
            if (e.key === "Escape") setDraft(current);
          }}
        />
      )}
      {field.description && <p className="line-clamp-2 type-caption text-muted-foreground">{field.description}</p>}
      {uses && nodeId && <WhereUsed fact={`${nodeId}.${field.key}`} />}
    </div>
  );
}

/** Where a fact is used: its home, the slots that copy it, the views that show it, and plain mentions. */
function WhereUsed({ fact }: { fact: string }) {
  const [changing, setChanging] = useState(false);
  const impact = useQuery({
    queryKey: ["impact", fact],
    queryFn: () => api<{ impact: Impact }>("impact", { fact }),
    staleTime: 30_000,
  });
  if (impact.isPending) return <p className="flex items-center gap-2 type-caption text-muted-foreground"><Spinner /> Looking…</p>;
  if (impact.error) return <p className="type-caption text-muted-foreground">Not a tracked fact: {String(impact.error)}</p>;
  const i = impact.data.impact;
  return (
    <div className="flex flex-col gap-1 rounded-md border p-2 type-caption">
      <p>Home: <span className="font-mono">{i.home.path}</span> ({i.home.home})</p>
      <p>{i.slots.length} {i.slots.length === 1 ? "slot copies" : "slots copy"} it{i.slots.some((s) => !s[3]) && <span className="text-message-warning-ink">, some out of date</span>}</p>
      <p>{i.views.length} {i.views.length === 1 ? "view shows" : "views show"} it · {i.mentions.length} {i.mentions.length === 1 ? "file mentions" : "files mention"} it</p>
      <ul className="selectable flex flex-col font-mono type-meta text-muted-foreground">
        {[...i.slots.map((s) => `${s[0]}:${s[1]}`), ...i.views.map((v) => `${v[0]}:${v[1]} (${v[2]})`), ...i.mentions.map((m) => `${m[0]} (${m[1]}×)`)].slice(0, 12).map((l) => <li key={l} className="truncate">{l}</li>)}
      </ul>
      {i.history.length > 0 && <p className="text-muted-foreground">{i.history.length} history {i.history.length === 1 ? "file keeps" : "files keep"} the old value</p>}
      <div>
        <Button variant="outline" onClick={() => setChanging(true)}>Change it everywhere…</Button>
      </div>
      <ImpactReview fact={fact} open={changing} onOpenChange={setChanging} />
    </div>
  );
}

export function Outline({ text, editor, onPick }: { text: string; editor: React.RefObject<EditorHandle | null>; onPick?: () => void }) {
  const headings = useMemo(() => outline(text), [text]);
  if (headings.length === 0) return <p className="type-body text-text-label">No headings.</p>;
  return (
    <ul className="flex flex-col type-ui" aria-label="Outline">
      {headings.map((h, n) => (
        <li key={n}>
          <button
            type="button"
            className="min-h-11 w-full truncate pe-3 text-left outline-none hover:bg-state-hover focus-visible:bg-accent"
            style={{ paddingInlineStart: `calc(var(--spacing) * ${3 * h.level})` }}
            onClick={() => {
              onPick?.();
              editor.current?.focusAt(h.from);
            }}
          >
            {h.text || <span className="text-muted-foreground">(empty heading)</span>}
          </button>
        </li>
      ))}
    </ul>
  );
}

const WIKILINKS = /\[\[([^\]\n]+)\]\]/g;

/** The files and skills this text links to, each with where it resolves (none when nothing matches). */
export function linksOut(text: string, entries: Entry[]): [string, string | undefined][] {
  const seen = new Map<string, string | undefined>();
  for (const m of text.matchAll(WIKILINKS)) {
    const target = m[1].split(/[#|]/)[0].trim();
    if (!seen.has(target)) seen.set(target, resolveLink(target, entries));
  }
  return [...seen];
}

/**
 * The note's links (drawn: "Links 03", Desktop / 06 and Mobile / 09; Y-12 part 4): what links
 * here, by how it links, then what this file links to. A row opens that note.
 */
export function NoteLinks({ path, text, entries, onOpen }: { path: string; text: string; entries: Entry[]; onOpen: (path: string) => void }) {
  const back = useQuery(backlinksQuery(path));
  const out = useMemo(() => linksOut(text, entries), [text, entries]);
  const sources = useMemo(() => {
    const by = new Map<string, string[]>();
    for (const b of back.data ?? []) by.set(b.source, [...new Set([...(by.get(b.source) ?? []), b.kind])]);
    return [...by];
  }, [back.data]);
  return (
    <div className="flex flex-col gap-8">
      <section aria-labelledby="note-links-here" className="flex flex-col">
        <SectionHeader id="note-links-here" title="Links here" count={back.data ? sources.length : undefined} />
        {back.isPending ? (
          <Skeleton variant="row" />
        ) : sources.length === 0 ? (
          <p className="type-body pt-3 text-text-label">Nothing links here.</p>
        ) : (
          <ul className="flex flex-col">
            {sources.map(([source, kinds]) => (
              <ListRow key={source} render={<li />} title={source} meta={kinds.join(" · ")} metaStyle="label" onClick={() => onOpen(source)} />
            ))}
          </ul>
        )}
      </section>
      <section aria-labelledby="note-links-out" className="flex flex-col">
        <SectionHeader id="note-links-out" title="Links out" count={out.length} />
        {out.length === 0 ? (
          <p className="type-body pt-3 text-text-label">No links in this file.</p>
        ) : (
          <ul className="flex flex-col">
            {out.map(([target, resolved]) => (
              <ListRow
                key={target}
                render={<li />}
                title={target}
                meta={resolved && resolved !== target ? resolved : undefined}
                metaStyle="label"
                status={resolved ? undefined : "Not found"}
                onClick={resolved ? () => onOpen(resolved) : undefined}
              />
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}

/** What the checks found in this file, and fixes waiting for it. */
export function Checks({ path, answer }: { path: string; answer: FileAnswer }) {
  const proposals = useQuery(proposalsQuery);
  const navigate = useNavigate();
  const waiting = (proposals.data ?? []).filter((p) => p.state === "proposed" && p.files.includes(path));
  return (
    <div className="flex flex-col gap-4">
      {answer.issues.length === 0 ? (
        <p className="flex items-center gap-2 type-body text-muted-foreground"><Icon name="checkmark--outline" /> The checks found nothing in this file.</p>
      ) : (
        <ul className="flex flex-col gap-3">
          {answer.issues.map((i, n) => (
            <li key={n} className="flex flex-col gap-1">
              <SeverityBadge severity={i.severity} className="self-start" />
              <p className="type-ui-emphasis">{i.summary}</p>
              <p className="type-caption text-muted-foreground">{i.fix}</p>
            </li>
          ))}
        </ul>
      )}
      {waiting.map((p) => (
        <div key={p.id}>
          <Button variant="outline" onClick={() => void navigate({ to: "/health", search: { tab: "fixes", fix: p.id } })}>
            <Icon name="tools" /> A fix is waiting: {p.title}
          </Button>
        </div>
      ))}
    </div>
  );
}
