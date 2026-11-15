// The peek (the briefs' Y-03, rule 4; contract 5.1b #10): an item of another section, laid over
// the right 648 of the content with no scrim. It is not modal: the page under it stays usable and
// never moves, and picking another row changes the peek. Its head has a back button when it was
// opened from another peek, the kind as its overline, the title, "Open in {section}", an overflow
// menu with Copy link, and close. Esc closes it, and closing clears it from the address. At medium
// width and on a phone it is a pushed screen (the frame's own).
import { useEffect, useState, type ReactNode } from "react";
import { AdaptiveMenuItem, AppFramePeek, Button, Icon, IconButton, OverflowMenu, Skeleton, useAppFrame } from "@unicron/ui";
import { CopyLinkKey, useCopyItemLink } from "@/shared/list-detail/copy-link";
import { CopyLinkItem } from "@/shared/list-detail/DetailActions";
import { Gone } from "@/shared/list-detail/Gone";
import { usePeekFrame } from "./context";

/**
 * One peek's frame. The content of a kind draws this, with its item's title. `footer` is the
 * item's action row, 24 under the content; `menu` adds rows after Copy link.
 */
export function Peek({ title, overline, webPath, anchor, menu, footer, children }: {
  title: string;
  /** In place of the kind's own word ("Check // links.resolve"). */
  overline?: ReactNode;
  /** The file the item is about, for Copy link's web form. */
  webPath?: string;
  anchor?: string;
  menu?: ReactNode;
  footer?: ReactNode;
  children: ReactNode;
}) {
  const f = usePeekFrame();
  if (!f) throw new Error("a Peek is drawn by a peek kind's Body (shared/peek)");
  const frame = useAppFrame();
  const copy = useCopyItemLink({ to: f.to, search: f.search, webPath, anchor });
  const go = `Open in ${f.section}`;
  return (
    <AppFramePeek
      open
      onOpenChange={(open) => !open && f.close()}
      title={title}
      overline={overline ?? f.label}
      actions={
        <>
          {f.back && <IconButton label="Back" icon="arrow--left" onClick={f.back} />}
          {/* On a phone the head keeps to its title; the way to the item's own section is in the menu. */}
          {!frame.phone && (
            <Button variant="ghost" size="sm" nativeButton={false} render={<a href={f.href} />}>
              {go} <Icon name="launch" />
            </Button>
          )}
          <OverflowMenu label={`More actions for ${title}`}>
            {frame.phone && <AdaptiveMenuItem icon="launch" onSelect={() => void (window.location.hash = f.href.replace(/^#/, ""))}>{go}</AdaptiveMenuItem>}
            <CopyLinkItem onSelect={copy} />
            {menu}
          </OverflowMenu>
          <CopyLinkKey copy={copy} />
        </>
      }
    >
      {/* A field row's action hangs 12 past the row so its word sits flush with the edge. The detail
          column has room for that; the peek's body would scroll sideways by it, so it is clipped here. */}
      <div data-slot="peek-content" className="overflow-x-clip pb-6">
        {children}
        {footer && <div data-slot="detail-actions" className="flex flex-wrap items-center gap-3 pt-6">{footer}</div>}
      </div>
    </AppFramePeek>
  );
}

/**
 * A peek whose item isn't read yet, or isn't there. A list arrives a moment after the page, so
 * this waits before it says the item is gone (Y-03, "Arriving on a link").
 */
export function PeekPending({ gone = false }: { gone?: boolean }) {
  const f = usePeekFrame();
  const [waited, setWaited] = useState(false);
  useEffect(() => {
    const t = setTimeout(() => setWaited(true), 3000);
    return () => clearTimeout(t);
  }, []);
  if (!f) return null;
  const missing = gone || waited;
  return (
    <AppFramePeek open onOpenChange={(open) => !open && f.close()} title={missing ? "Nothing to show" : f.label} overline={f.label}>
      {missing ? (
        <Gone onBack={f.close} backLabel="Close" />
      ) : (
        <div className="flex flex-col gap-5" aria-busy>
          <Skeleton />
          <Skeleton />
          <Skeleton />
        </div>
      )}
    </AppFramePeek>
  );
}
