import { useQueryClient } from "@tanstack/react-query";
import { CopyLink, Fact } from "@/components/DetailSheet";
import { Rich } from "@/components/Rich";
import { fileQuery, type Project } from "@/lib/engine";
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
