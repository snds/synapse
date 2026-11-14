// A list row with its actions, from one declaration (model.ts says the rules). On a phone the row
// swipes: right for the leading action, left for the trailing ones, the outermost primary, through
// Unicron's SwipeRow (the 24 px edge, the thresholds, the snap under reduced motion are its own).
// Everywhere the same actions are in the row's overflow menu: shown on hover and focus with a
// mouse and always on touch, opened by the Menu key, Shift+F10 and a right click (ListRow's own).
// Wider than a phone nothing swipes (the app spec: row swipes are a phone gesture), so the menu is
// the one way in, and it lists the same actions in the same order.
import type { ReactElement } from "react";
import { DropdownMenuItem, DropdownMenuSeparator, Icon, ListRow, SwipeRow, useAppFrame, type IconName, type ListRowProps, type SwipeRowAction } from "@unicron/ui";
import { menuOrder, swipeActions, type RowActions } from "./model";

// The ListRow props a row with actions takes. Each is passed to ListRow by name: a spread onto a
// Unicron part is something the design-system ratchet counts.
export type RowWithActionsProps = Pick<ListRowProps, "leading" | "title" | "meta" | "metaStyle" | "detail" | "badge" | "status" | "selected" | "onClick" | "action" | "menuLabel"> & {
  actions: RowActions;
};

/** Menu items for the given entries, each with its icon, as SwipeRow's own items draw them. */
function items(list: ReturnType<typeof menuOrder>) {
  return list.map((m, i) => (
    <DropdownMenuItem key={`${i}-${m.label}`} disabled={m.disabled} onClick={m.activate}>
      {m.icon ? <Icon name={m.icon as IconName} /> : null}
      {m.label}
    </DropdownMenuItem>
  ));
}

/** One row of a `<ul>`, with its swipe and menu actions. */
export function RowWithActions({ actions, leading, title, meta, metaStyle, detail, badge, status, selected, onClick, action, menuLabel }: RowWithActionsProps): ReactElement {
  const frame = useAppFrame();
  const swipe = swipeActions(actions);
  const swipes = !!swipe.leading || swipe.trailing.length > 0;
  if (frame.phone && swipes) {
    // The swipe's actions join ListRow's menu by themselves (SwipeRow hands them over); the
    // declaration's own menu items follow them.
    const own = items(menuOrder({ menu: actions.menu }));
    return (
      <li>
        <SwipeRow leading={swipe.leading as SwipeRowAction | undefined} trailing={swipe.trailing as SwipeRowAction[]} menuLabel={menuLabel}>
          <ListRow leading={leading} title={title} meta={meta} metaStyle={metaStyle} detail={detail} badge={badge} status={status} selected={selected} onClick={onClick} action={action} menuLabel={menuLabel} menu={own.length ? own : undefined} />
        </SwipeRow>
      </li>
    );
  }
  const all = menuOrder(actions);
  const swipeCount = all.length - (actions.menu?.length ?? 0);
  const drawn = items(all);
  // A rule between the row's actions and the menu's own items, as on a phone.
  const menu = swipeCount > 0 && swipeCount < all.length ? [...drawn.slice(0, swipeCount), <DropdownMenuSeparator key="rule" />, ...drawn.slice(swipeCount)] : drawn;
  return <ListRow leading={leading} title={title} meta={meta} metaStyle={metaStyle} detail={detail} badge={badge} status={status} selected={selected} onClick={onClick} action={action} menuLabel={menuLabel} render={<li />} menu={menu.length ? menu : undefined} />;
}
