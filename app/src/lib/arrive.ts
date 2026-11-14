/**
 * Marks what a link pointed at once it's on screen (D107; the briefs' Y-03): scrolled into view
 * and ringed for a moment ([data-arrived], in app-extension.css). Under reduced motion it is
 * scrolled to at once and not ringed: the ring is a fade, and the row is already selected. `item` names it (`[data-item]`); without one, the
 * selected row (`aria-current="true"`) is it. Screens draw after the data arrives, so this looks
 * for a few seconds before giving up.
 */
export function arrive(item?: string, tries = 40): void {
  const find = () =>
    (item ? document.querySelector<HTMLElement>(`[data-item="${CSS.escape(item)}"]`) : null) ??
    (item ? null : document.querySelector<HTMLElement>('main [aria-current="true"]'));
  const step = (left: number) => {
    const el = find();
    if (!el) {
      if (left > 0) setTimeout(() => step(left - 1), 75);
      return;
    }
    const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    el.scrollIntoView({ block: "center", behavior: still ? "auto" : "smooth" });
    if (still) return;
    el.setAttribute("data-arrived", "");
    setTimeout(() => el.removeAttribute("data-arrived"), 2400);
  };
  step(tries);
}
