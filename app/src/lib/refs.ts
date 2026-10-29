/**
 * An ask's references (plan 14 §12.5): workspace and repo files open in a sheet at their anchor,
 * web addresses open in the browser (Q10).
 */

/** A web address (or mail): it opens in the browser, never in a sheet. */
export const isWeb = (r: string) => r.includes("://") || r.startsWith("mailto:");

/** A reference as a short label: the file's name and its anchor, or the address without its scheme. */
export function refLabel(r: string): string {
  if (isWeb(r)) return r.replace(/^https?:\/\//, "").replace(/\/$/, "");
  const [file, anchor] = r.split("#");
  const name = file ? file.split("/").pop()! : "this file";
  return anchor ? `${name} § ${anchor}` : name;
}

/** A question's markdown links as their words; the targets are listed under it. */
export const linkWords = (q: string) => q.replace(/\[([^\]]*)\]\([^)]*\)/g, "$1");
