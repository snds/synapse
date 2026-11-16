// The row-action flags (contract 6.4; rules 7.3): a full swipe never runs an action that can't be
// taken back, and never approves or spends. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { fullSwipe, hasActions, menuOrder, swipeActions, toSwipe, type RowAction, type RowActions } from "./model.ts";

/** An action that notes each time it runs or opens its review. */
function spy() {
  const ran: string[] = [];
  return {
    ran,
    run: (label: string, reversible?: boolean): RowAction => ({ label, icon: "document", run: () => ran.push(`run ${label}`), reversible }),
    confirm: (label: string): RowAction => ({ label, icon: "bot", confirm: true, review: () => ran.push(`review ${label}`) }),
  };
}

/** Does what a full swipe does with the action it reaches, by the rule fullSwipe states. */
function swipeFully(a: ReturnType<typeof toSwipe> | undefined) {
  const what = fullSwipe(a);
  if (!a || what === "open-only") return;
  if (a.confirm) a.onReview();
  else a.onAction();
}

test("a full swipe runs a reversible action", () => {
  const s = spy();
  const { trailing } = swipeActions({ trailing: [s.run("Draft", true)] });
  assert.equal(fullSwipe(trailing.at(-1)), "run");
  swipeFully(trailing.at(-1));
  assert.deepEqual(s.ran, ["run Draft"]);
});

test("a full swipe never runs an action that isn't reversible: the row only opens", () => {
  const s = spy();
  for (const reversible of [false, undefined]) {
    const { trailing } = swipeActions({ trailing: [s.run("Delete", reversible)] });
    assert.equal(fullSwipe(trailing.at(-1)), "open-only");
    swipeFully(trailing.at(-1));
  }
  assert.deepEqual(s.ran, []);
});

test("a confirm action is never run by the row: a full swipe opens its review", () => {
  const s = spy();
  const a = toSwipe(s.confirm("Fix"));
  assert.equal(a.confirm, true);
  // It carries no action to run at all, so no path through SwipeRow can run one.
  assert.equal("onAction" in a, false);
  assert.equal(fullSwipe(a), "review");
  swipeFully(a);
  assert.deepEqual(s.ran, ["review Fix"]);
});

test("a confirm action stays confirm even if it is also called reversible", () => {
  const s = spy();
  const odd = { ...s.confirm("Approve"), reversible: true } as unknown as RowAction;
  const a = toSwipe(odd);
  assert.equal(a.confirm, true);
  assert.equal(fullSwipe(a), "review");
});

test("a disabled action does nothing on a full swipe or from the menu", () => {
  const s = spy();
  const d: RowActions = { trailing: [{ ...s.run("Draft", true), disabled: true }] };
  assert.equal(fullSwipe(swipeActions(d).trailing[0]), "open-only");
  for (const m of menuOrder(d)) m.activate();
  assert.deepEqual(s.ran, []);
});

test("the leading action takes the same rule", () => {
  const s = spy();
  const open = swipeActions({ leading: s.run("Open", true) }).leading;
  assert.equal(fullSwipe(open), "run");
  const approve = swipeActions({ leading: s.confirm("Approve") }).leading;
  assert.equal(fullSwipe(approve), "review");
});

test("the menu lists every swipe action, leading first, then trailing inside out, then its own items", () => {
  const s = spy();
  const d: RowActions = {
    leading: s.run("Open", true),
    trailing: [s.run("Ignore"), s.confirm("Fix")],
    menu: [{ label: "Copy link", run: () => s.ran.push("run Copy link") }],
  };
  assert.deepEqual(menuOrder(d).map((m) => m.label), ["Open", "Ignore", "Fix", "Copy link"]);
  // From the menu a confirm action opens its review too; nothing approves from a row.
  for (const m of menuOrder(d)) m.activate();
  assert.deepEqual(s.ran, ["run Open", "run Ignore", "review Fix", "run Copy link"]);
});

test("a row with no actions has nothing to swipe and no menu", () => {
  assert.equal(hasActions({}), false);
  assert.equal(hasActions({ trailing: [] }), false);
  assert.equal(hasActions({ menu: [{ label: "Copy link", run: () => {} }] }), true);
});

test("a short tile word carries its full words for the menu and a screen reader (Synapse 21)", () => {
  const s = spy();
  const fix = { ...s.confirm("Fix"), long: "Fix with Claude Code" };
  const a = toSwipe(fix);
  assert.equal(a.label, "Fix");
  assert.equal((a as { menuLabel?: string }).menuLabel, "Fix with Claude Code");
  assert.equal(menuOrder({ trailing: [fix] })[0].label, "Fix with Claude Code");
  // An action whose word is already whole carries no second one.
  assert.equal((toSwipe(s.run("Draft")) as { menuLabel?: string }).menuLabel, undefined);
});
