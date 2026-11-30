// Settings › Helper model and the tray's helper row (tray design G6, approved 2026-11-28): what the
// service says about the helper, in words.

export type HelperView = {
  status: "absent" | "downloading" | "ready" | "failed";
  bytes: number;
  size: number;
  /** This build can fetch it: its file is published and checked. */
  available: boolean;
  /** This computer has the memory and disk for it. */
  fits: boolean;
  /** Warpcore is on this computer and uses the same one (D2). */
  shared: boolean;
  last_used: string | null;
  error: string | null;
  removed: string | null;
  /** Ready, but it hasn't run for a day. */
  down: boolean;
};

const gb = (bytes: number) => `${(bytes / 1e9).toFixed(1)} GB`;

/** The top row: its second line, its state, and the one action it offers. */
export function helperWords(h: HelperView | undefined, other: string): { detail: string; state: string | null; action: "download" | "retry" | null } {
  if (!h) return { detail: "Looking…", state: null, action: null };
  const shared = h.shared ? ` · shared with ${other}` : "";
  switch (h.status) {
    case "ready":
      return { detail: `On this computer · ${gb(h.bytes || h.size)}${shared}`, state: "Ready", action: null };
    case "downloading":
      return { detail: `Downloading · ${gb(h.bytes)} of ${gb(h.size)}`, state: "Downloading", action: null };
    case "failed":
      return { detail: `The download stopped${h.error ? `: ${h.error}` : ""}. What arrived is kept.`, state: null, action: h.available ? "retry" : null };
    case "absent":
      if (!h.available) return { detail: "Not on this computer. It comes with an update; jobs use plain wording until then.", state: null, action: null };
      if (!h.fits) return { detail: `This computer needs 8 GB of memory and ${gb(h.size + 2e9)} free.`, state: null, action: null };
      return { detail: `Not on this computer · ${gb(h.size)}`, state: null, action: "download" };
  }
}
