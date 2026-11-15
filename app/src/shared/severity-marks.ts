// Severity as a mark (the briefs' Y-07; f-severity-icon): one shape per level, so no level rests
// on colour. Only critical takes a colour (`critical-text`); the rest are drawn in the text's own
// ink. The word is in the tooltip and read aloud (severity.tsx draws it).
//
// No imports and no React, so `npm test` checks the map directly.

export const SEVERITIES = ["critical", "high", "medium", "low", "info"] as const;
export type Severity = (typeof SEVERITIES)[number];

export type SeverityMarkOf = {
  /** The word: the tooltip, and what a screen reader says. */
  word: string;
  /** The Carbon glyph. */
  icon: "misuse--outline" | "warning--alt" | "warning--diamond" | "information--square" | "information";
  /** Whether the mark takes the critical ink. Only critical does. */
  critical: boolean;
};

export const SEVERITY_MARK: Record<Severity, SeverityMarkOf> = {
  critical: { word: "Critical", icon: "misuse--outline", critical: true },
  high: { word: "High", icon: "warning--alt", critical: false },
  medium: { word: "Medium", icon: "warning--diamond", critical: false },
  low: { word: "Low", icon: "information--square", critical: false },
  info: { word: "Info", icon: "information", critical: false },
};

const RANK: Record<Severity, number> = { critical: 0, high: 1, medium: 2, low: 3, info: 4 };

/** The worst of some severities; `info` when there are none. */
export const worstOf = (all: readonly Severity[]): Severity => all.reduce<Severity>((w, s) => (RANK[s] < RANK[w] ? s : w), "info");
