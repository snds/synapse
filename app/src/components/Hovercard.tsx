import { cloneElement, useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { cn } from "@unicron/ui";

/**
 * Hovercard (Sean's notes, 2026-11-07, f-hovercard): like a tooltip, it opens on hover, but its frame
 * has a minimum and a maximum width so its content wraps instead of running into one long line, and
 * it can hold more than text. Text reads from the start of the line, by the language's direction.
 * It opens where the pointer entered the trigger and stays put while open, so it never chases the
 * pointer. Not in Unicron yet: this is the shape to upstream.
 */
export const HOVERCARD_SURFACE =
  "z-50 max-w-[min(22rem,calc(100vw-2rem))] min-w-[12rem] rounded-md border bg-popover p-3 text-start type-support break-words whitespace-normal text-popover-foreground shadow-md";

/**
 * The card itself, placed once at a point: below and after it, or above it, or moved in when the
 * window's edge is near. It doesn't take the pointer, so it never gets in the way of what's under it.
 */
function CardAt({ x, y, children, className }: { x: number; y: number; children: React.ReactNode; className?: string }) {
  const card = useRef<HTMLDivElement>(null);
  const [place, setPlace] = useState<{ left: number; top: number } | null>(null);
  useLayoutEffect(() => {
    if (!card.current) return;
    const r = card.current.getBoundingClientRect();
    const pad = 16;
    const gap = 12;
    const left = Math.max(pad, Math.min(x, window.innerWidth - r.width - pad));
    const below = y + gap;
    const top = below + r.height + pad <= window.innerHeight ? below : Math.max(pad, y - gap - r.height);
    setPlace({ left, top });
  }, [x, y]);
  return createPortal(
    <div
      ref={card}
      role="tooltip"
      className={cn(HOVERCARD_SURFACE, "pointer-events-none fixed", !place && "invisible", className)}
      style={{ left: place?.left ?? 0, top: place?.top ?? 0 }}
    >
      {children}
    </div>,
    document.body,
  );
}

/** A hovercard on one trigger: `children` is the trigger, `content` what the card shows. */
export function Hovercard({ content, children, delay = 500, className }: {
  content: React.ReactNode;
  children: React.ReactElement<React.HTMLAttributes<HTMLElement>>;
  delay?: number;
  className?: string;
}) {
  const [shown, setShown] = useState<{ x: number; y: number } | null>(null);
  const timer = useRef<number | undefined>(undefined);
  const at = useRef({ x: 0, y: 0 });
  useEffect(() => () => window.clearTimeout(timer.current), []);
  const p = children.props;
  const trigger = cloneElement(children, {
    onPointerEnter: (e: React.PointerEvent<HTMLElement>) => {
      p.onPointerEnter?.(e);
      if (e.pointerType === "touch") return;
      at.current = { x: e.clientX, y: e.clientY };
      timer.current = window.setTimeout(() => setShown({ ...at.current }), delay);
    },
    onPointerMove: (e: React.PointerEvent<HTMLElement>) => {
      p.onPointerMove?.(e);
      if (!shown) at.current = { x: e.clientX, y: e.clientY };
    },
    onPointerLeave: (e: React.PointerEvent<HTMLElement>) => {
      p.onPointerLeave?.(e);
      window.clearTimeout(timer.current);
      setShown(null);
    },
  });
  return (
    <>
      {trigger}
      {shown && <CardAt x={shown.x} y={shown.y} className={className}>{content}</CardAt>}
    </>
  );
}

/** True when an element's text is cut short: an ellipsis on one line, or a line clamp. */
export function isCutShort(el: HTMLElement): boolean {
  const s = getComputedStyle(el);
  const ellipsis = s.textOverflow === "ellipsis" && el.scrollWidth > el.clientWidth + 1;
  const clamped = s.webkitLineClamp !== "none" && s.webkitLineClamp !== "" && el.scrollHeight > el.clientHeight + 1;
  return ellipsis || clamped;
}

const holds = (el: Element, x: number, y: number) => {
  const r = el.getBoundingClientRect();
  return x >= r.left && x <= r.right && y >= r.top && y <= r.bottom;
};

/**
 * The cut text at a point of a list row. A row's main control is stretched over the whole row, so
 * it takes the pointer for every text under it, and the text has to be found by where it is. The
 * row covers `TruncatedText` too, whose own card then never opens, so that text is read here.
 */
function cutShortInRow(from: EventTarget | null, x: number, y: number): HTMLElement | null {
  const row = from instanceof Element ? from.closest("[data-slot=list-row-main]")?.closest("[data-slot=list-row]") : null;
  if (!row) return null;
  for (const el of row.querySelectorAll<HTMLElement>("*")) if (holds(el, x, y) && isCutShort(el)) return el;
  return null;
}

/** The nearest element at or above `from` whose text is cut short, if any. */
function cutShortFrom(from: EventTarget | null): HTMLElement | null {
  let el = from instanceof HTMLElement ? from : null;
  for (let n = 0; el && n < 4; n += 1, el = el.parentElement) {
    // Unicron's TruncatedText shows its own full text (lines, a middle cut, at the pointer: contract
    // 5.1c C17), so text cut by it is left to it; this catch-all covers every other cut text.
    if (el.closest("[data-no-hovercard], [data-slot=truncated-text], input, textarea, [contenteditable=true]")) return null;
    if (isCutShort(el)) return el;
  }
  return null;
}

/**
 * Every cut-off text in the app, in one place (f-hovercard; the briefs' Y-03, "Cut text"), so no
 * screen has to opt in: hovering text that ends in an ellipsis or a line clamp shows the whole of
 * it in a hovercard, opened where the pointer is. New screens cut text with Unicron's
 * `TruncatedText`, which does the same and adds keyboard focus; this catch-all stands behind it. Text that fits
 * shows nothing. Mounted once, in the shell; an element opts out with `data-no-hovercard`.
 */
export function CutTextHovercard({ delay = 600 }: { delay?: number }) {
  const [shown, setShown] = useState<{ text: string; x: number; y: number } | null>(null);
  useEffect(() => {
    let timer: number | undefined;
    let over: HTMLElement | null = null;
    // Text whose card was put away stays quiet until the pointer has left it.
    let quiet: HTMLElement | null = null;
    let at = { x: 0, y: 0 };
    const clear = () => {
      window.clearTimeout(timer);
      timer = undefined;
    };
    const hide = () => {
      clear();
      over = null;
      setShown(null);
    };
    const onOver = (e: PointerEvent) => {
      if (e.pointerType === "touch") return;
      const el = cutShortFrom(e.target) ?? cutShortInRow(e.target, e.clientX, e.clientY);
      if (el !== quiet) quiet = null;
      if (el === over || (el && el === quiet)) return;
      hide();
      if (!el) return;
      over = el;
      at = { x: e.clientX, y: e.clientY };
      timer = window.setTimeout(() => {
        const text = el.innerText.trim();
        if (text && isCutShort(el)) setShown({ text, ...at });
      }, delay);
    };
    // The pointer's spot when the card opens is where it stays (it never chases the pointer).
    // Within a row the pointer goes from text to text with no new `pointerover`, so it's looked up again.
    const onMove = (e: PointerEvent) => {
      if (e.target instanceof Element && e.target.closest("[data-slot=list-row-main]")) onOver(e);
      if (timer) at = { x: e.clientX, y: e.clientY };
    };
    const putAway = () => {
      quiet = over ?? quiet;
      hide();
    };
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && putAway();
    document.addEventListener("pointerover", onOver);
    document.addEventListener("pointermove", onMove, { passive: true });
    document.addEventListener("pointerdown", putAway, true);
    document.addEventListener("scroll", putAway, true);
    window.addEventListener("blur", hide);
    document.addEventListener("keydown", onKey);
    return () => {
      clear();
      document.removeEventListener("pointerover", onOver);
      document.removeEventListener("pointermove", onMove);
      document.removeEventListener("pointerdown", putAway, true);
      document.removeEventListener("scroll", putAway, true);
      window.removeEventListener("blur", hide);
      document.removeEventListener("keydown", onKey);
    };
  }, [delay]);

  if (!shown) return null;
  return <CardAt x={shown.x} y={shown.y}>{shown.text}</CardAt>;
}
