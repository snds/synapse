// A section's views (the briefs' 4.0, "Views"): Unicron's line tabs right under the page head and
// above any filter chips, bound to the address (`tab` or `view`), so a view is a link like any
// other. The first view is the address with no parameter. This replaces the pane bar of tabs.
import { useNavigate, useRouterState } from "@tanstack/react-router";
import { Tabs, TabsList, TabsTrigger, formatListCount } from "@unicron/ui";
import type { Params } from "./selection";

export type View<T extends string> = {
  id: T;
  label: string;
  /** How many the view holds, after its name (`Fixes 03`). */
  count?: number;
};

export function ViewsRow<T extends string>({ label, param = "tab", views, clears = [], value: shownValue, onValueChange }: {
  /** The row's name ("Checks' views"). */
  label: string;
  /** The parameter the view is kept in. */
  param?: "tab" | "view";
  /** The views in order. The first is the address with no parameter. */
  views: readonly View<T>[];
  /** Parameters that belong to one view (its selection, its filter) and go when the view changes. */
  clears?: readonly string[];
  /**
   * For a section whose views live at more than one address (Knowledge's Graph is `/graph`): the
   * view on show, and what a press does. Left out, the row reads and writes `param`.
   */
  value?: T;
  onValueChange?: (next: T) => void;
}) {
  const navigate = useNavigate();
  const raw = useRouterState({ select: (s) => String((s.location.search as Params)[param] ?? "") });
  const first = views[0].id;
  const value = shownValue ?? views.find((v) => v.id === raw)?.id ?? first;
  return (
    <Tabs
      value={value}
      onValueChange={(next) =>
        onValueChange ? onValueChange(next as T) : void navigate({
          to: "." as never,
          search: ((prev: Params) => {
            const out: Params = { ...prev };
            for (const c of clears) delete out[c];
            if (next === first) delete out[param];
            else out[param] = next;
            return out;
          }) as never,
          replace: true,
        })
      }
    >
      <TabsList variant="line" aria-label={label}>
        {views.map((v) => (
          <TabsTrigger key={v.id} value={v.id}>
            {v.label}
            {v.count !== undefined && <span className="tabular-nums">{formatListCount(v.count)}</span>}
          </TabsTrigger>
        ))}
      </TabsList>
    </Tabs>
  );
}
