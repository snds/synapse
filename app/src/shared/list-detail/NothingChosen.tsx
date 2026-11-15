import { EmptyState } from "@unicron/ui";

/**
 * A detail column with nothing in it (the briefs' 4.0; cross-app decisions 9): the section as
 * the overline, "Nothing open.", and what to pick. `thing` comes with its article ("a check").
 */
export function NothingChosen({ section, thing }: { section: string; thing: string }) {
  return <EmptyState overline={section} title="Nothing open." body={`Pick ${thing} to see it here.`} />;
}
