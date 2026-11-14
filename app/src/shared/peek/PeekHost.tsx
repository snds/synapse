// The peek the address names (`peek=<kind>:<id>`), drawn once for the whole shell, inside the
// frame's content. This is the file that loads the registry, and with it every place's kinds; the
// frame itself (Peek.tsx) does not, so a screen can draw in a peek without loading them.
import { useEffect, useRef, useState } from "react";
import { useNavigate, useRouterState } from "@tanstack/react-router";
import { nextPeekTrail, peekBehind, withPeek, type Params } from "@/shared/list-detail/selection";
import { parsePeek, str } from "@/shared/search-params";
import { hrefTo } from "@/shell/nav";
import { PeekContext, type PeekFrame } from "./context";
import { takeOpener, useClosePeek } from "./open";
import { PeekPending } from "./Peek";
import { PEEK_KINDS } from "./registry";

/**
 * The peek the address names, drawn once for the whole shell, inside the frame's content. A kind
 * no place declares shows as gone.
 */
export function PeekHost() {
  const raw = useRouterState({ select: (s) => str((s.location.search as Params).peek) });
  const navigate = useNavigate();
  const close = useClosePeek();
  const [trail, setTrail] = useState<string[]>(() => nextPeekTrail([], raw));
  useEffect(() => setTrail((t) => nextPeekTrail(t, raw)), [raw]);
  // Closing hands focus back to what opened the peek, when it is still there.
  const was = useRef(raw);
  useEffect(() => {
    if (was.current && !raw) {
      const el = takeOpener();
      if (el?.isConnected) el.focus();
    }
    was.current = raw;
  }, [raw]);

  const peek = parsePeek(raw);
  if (!peek) return null;
  const kind = PEEK_KINDS.get(peek.kind);
  const behind = peekBehind(trail);
  const own = kind?.to(peek.id);
  const frame: PeekFrame = {
    kind: peek.kind,
    id: peek.id,
    label: kind?.label ?? "Peek",
    section: kind?.section ?? "",
    to: own?.to ?? "/",
    search: own?.search ?? {},
    href: own ? hrefTo(own.to, own.search) : hrefTo("/"),
    close,
    back: behind
      ? () => {
          const to = parsePeek(behind);
          void navigate({ to: "." as never, search: ((prev: Params) => withPeek(prev, to)) as never, replace: true });
        }
      : null,
  };
  return (
    // Keyed by the item, so one item's state (a list paged further, a field typed in) never shows on the next.
    <PeekContext.Provider value={frame} key={raw}>
      {kind ? <kind.Body id={peek.id} /> : <PeekPending gone />}
    </PeekContext.Provider>
  );
}
