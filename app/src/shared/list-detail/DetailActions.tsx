// A detail's actions, said once (the briefs' 4.0): on a desktop and at medium width they are one
// row 24 under the content, primary first, then secondary, then text; on a phone the same
// declaration becomes the bottom row's two float buttons (shared/phone-actions.ts): a neutral
// overflow button holding everything but the primary, and the primary with its word shown
// (cross-app decisions 10: a button that approves, allows or spends shows its word).
import type { ReactNode } from "react";
import { AdaptiveMenuItem, Button, FloatButton, Icon, OverflowMenu, useAppFrame, type IconName } from "@unicron/ui";
import { keys } from "@/lib/keys";
import { usePhoneActions } from "@/shared/phone-actions";

export type DetailAction = {
  label: string;
  icon?: IconName;
  /** What it does. A link goes in `href` instead. */
  onSelect?: () => void;
  href?: string;
  disabled?: boolean;
  /** Working: the button keeps its label (4.0). */
  loading?: boolean;
  /** The word on the phone's primary button, in a word or two ("Fix", "Copy prompt"). Default: the label. */
  short?: string;
};

export type DetailActionsProps = {
  /** What the actions are for: the overflow button's name ("More actions for {subject}"). */
  subject: string;
  primary?: DetailAction;
  secondary?: readonly DetailAction[];
  /** Text buttons, after the secondary ones. */
  text?: readonly DetailAction[];
  /** One line under the row: what the primary just did, or what happens next. */
  caption?: ReactNode;
  /** Copy link, for the phone's overflow menu. On a desktop it is in the head's own menu. */
  onCopyLink?: () => void;
  /** Say the actions to the phone's chrome. On by default; off where the screen says its own. */
  phone?: boolean;
};

function InlineButton({ a, variant }: { a: DetailAction; variant: "default" | "secondary" | "ghost" }) {
  const words = (
    <>
      {a.icon && <Icon name={a.icon} />} {a.label}
    </>
  );
  return a.href ? (
    <Button variant={variant} nativeButton={false} render={<a href={a.href} />}>{words}</Button>
  ) : (
    <Button variant={variant} disabled={a.disabled} loading={a.loading} onClick={a.onSelect}>{words}</Button>
  );
}

const go = (a: DetailAction) => () => (a.href ? void (window.location.hash = a.href.replace(/^#/, "")) : a.onSelect?.());

/** The actions on a phone: said to the chrome, which draws them in the bottom row. Draws nothing itself. */
function PhoneActions({ subject, primary, secondary = [], text = [], onCopyLink }: DetailActionsProps) {
  const rest = [...secondary, ...text];
  usePhoneActions({
    start:
      rest.length > 0 || onCopyLink ? (
        <OverflowMenu label={`More actions for ${subject}`} trigger={<FloatButton label={`More actions for ${subject}`} icon="overflow-menu--horizontal" size="l" />}>
          {rest.map((a) => (
            <AdaptiveMenuItem key={a.label} icon={a.icon} disabled={a.disabled} onSelect={go(a)}>{a.label}</AdaptiveMenuItem>
          ))}
          {onCopyLink && <AdaptiveMenuItem icon="link" onSelect={onCopyLink}>Copy link</AdaptiveMenuItem>}
        </OverflowMenu>
      ) : undefined,
    end: primary ? (
      <FloatButton kind="primary" size="l" extended icon={primary.icon} label={primary.short ?? primary.label} disabled={primary.disabled} onClick={go(primary)} />
    ) : undefined,
  });
  return null;
}

export function DetailActions(props: DetailActionsProps) {
  const frame = useAppFrame();
  const { primary, secondary = [], text = [], caption, phone = true } = props;
  const none = !primary && secondary.length === 0 && text.length === 0;
  return (
    <>
      {frame.phone && phone && <PhoneActions {...props} />}
      {!frame.phone && !none && (
        <div data-slot="detail-actions" className="flex flex-wrap items-center gap-3 pt-6">
          {primary && <InlineButton a={primary} variant="default" />}
          {secondary.map((a) => <InlineButton key={a.label} a={a} variant="secondary" />)}
          {text.map((a) => <InlineButton key={a.label} a={a} variant="ghost" />)}
        </div>
      )}
      {caption && <p className="type-caption pt-3 text-text-label" role="status">{caption}</p>}
    </>
  );
}

/** "Copy link" as a row of an overflow menu, with its key. */
export function CopyLinkItem({ onSelect }: { onSelect: () => void }) {
  return <AdaptiveMenuItem icon="link" shortcut={keys("⌘⇧C")} onSelect={onSelect}>Copy link</AdaptiveMenuItem>;
}
