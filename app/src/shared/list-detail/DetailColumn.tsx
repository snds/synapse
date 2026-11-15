// What stands in a detail column (the briefs' 4.0, "List + detail"): the detail's head (overline,
// title, a status), then its content, then its action row. The head's end holds the focus toggle
// (Y-03, rule 5) and an overflow menu with Copy link (D107).
import { createContext, useContext, useEffect, useRef, type ReactNode } from "react";
import { AppFrameInset, IconButton, OverflowMenu, useAppFrame } from "@unicron/ui";
import { PlaceHead } from "@/shared/PlaceHead";
import { PeekOpenContext } from "@/shared/peek/context";
import { CopyLinkKey, useCopyItemLink, type LinkTo } from "./copy-link";
import { CopyLinkItem, DetailActions, type DetailActionsProps } from "./DetailActions";
import { takePress, useAddressFocus } from "./useAddressSelection";

/**
 * What a detail column tells the content drawn in it. A screen not yet rebuilt opens its item in a
 * `DetailSheet`; inside a detail column that same sheet stands in the column instead (DetailSheet
 * reads this), so its content shows in the new frame until its lane rebuilds it.
 */
export type DetailColumnFrame = {
  /** The section, for "Nothing open." */
  section: string;
  /** What to pick, with its article ("a fix"). */
  thing: string;
};
export const DetailColumnContext = createContext<DetailColumnFrame | null>(null);
export const useDetailColumn = () => useContext(DetailColumnContext);

/** Reading at length (Y-03, rule 5): one toggle that hides the list and brings it back. */
export function FocusToggle() {
  const frame = useAppFrame();
  const [on, set] = useAddressFocus();
  // Only beside a list is there a list to hide.
  if (frame.phone || frame.layout !== "expanded") return null;
  return <IconButton label="Hide the list" icon={on ? "minimize" : "maximize"} aria-pressed={on} onClick={() => set(!on)} />;
}

export type DetailColumnProps = Partial<Omit<DetailActionsProps, "subject" | "onCopyLink">> & {
  /** Mono caps, with ` // ` between facts. */
  overline?: ReactNode;
  title: string;
  /** A status Badge after the title. */
  status?: ReactNode;
  /** More rows for the head's overflow menu, after Copy link. */
  menu?: ReactNode;
  /** What Copy link copies. Left out, the address on screen. */
  link?: LinkTo | false;
  /** Actions drawn as given, for content that still brings its own buttons. */
  actions?: ReactNode;
  /** The head's size: `sm` (the title role) by default; `md` where the frame draws the title large (the note). */
  size?: "md" | "sm";
  /** The screen says its own phone actions (`usePhoneActions`); this column then says none. */
  ownPhoneActions?: boolean;
  children: ReactNode;
};

export function DetailColumn({ overline, title, status, menu, link, actions, primary, secondary, text, caption, size = "sm", ownPhoneActions, children }: DetailColumnProps) {
  const frame = useAppFrame();
  const peekOpen = useContext(PeekOpenContext);
  const copy = useCopyItemLink(link || {});
  const box = useRef<HTMLDivElement>(null);
  // On a phone the menu is the bottom row's overflow button, and there is no list to hide.
  const tools = !frame.phone;
  // Opened by a press, the detail takes focus at its title, not its first button (4.0, "Focus").
  useEffect(() => {
    if (!takePress()) return;
    const h = box.current?.querySelector<HTMLElement>("[data-slot=page-head-title]");
    if (!h) return;
    h.tabIndex = -1;
    h.focus({ preventScroll: true });
  }, [title]);
  return (
    <AppFrameInset>
      <div ref={box} data-slot="detail-column" className="flex flex-col">
        {/* The focus toggle and the menu stand at the head's top corner, on the overline's line. The
            head keeps clear of them, so a long overline or title never runs under them. */}
        <div className="relative">
          <div className={tools ? "pe-24" : undefined}>
            <PlaceHead size={size} waiting={false} plain overline={overline} title={title} status={status} gap="sm" />
          </div>
          {tools && (
            <div data-slot="detail-tools" className="absolute end-0 -top-3 flex items-center gap-1">
              <FocusToggle />
              {link !== false && (
                <OverflowMenu label={`More actions for ${title}`}>
                  <CopyLinkItem onSelect={copy} />
                  {menu}
                </OverflowMenu>
              )}
            </div>
          )}
        </div>
        {link !== false && <CopyLinkKey copy={copy} primary={!peekOpen} />}
        {children}
        {actions && <div data-slot="detail-actions" className="flex flex-wrap items-center gap-3 pt-6">{actions}</div>}
        <DetailActions subject={title} primary={primary} secondary={secondary} text={text} caption={caption} onCopyLink={link === false ? undefined : copy} phone={!ownPhoneActions} />
      </div>
    </AppFrameInset>
  );
}
