// The page's clock for the phone's countdowns: one tick a second, only while something counts.
import { useEffect, useState } from "react";

/** Now, on this page's clock, refreshed each second while `running`. */
export function useNow(running: boolean): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!running) return;
    setNow(Date.now());
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, [running]);
  return now;
}

/** Goes to an address inside the app (`#/health?tab=fixes`), for a control that isn't a link. */
export const goTo = (href: string) => void (window.location.hash = href.replace(/^#/, ""));
