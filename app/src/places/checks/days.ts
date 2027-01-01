// A day as the address and the service write it (`2027-01-20`), and as a person reads it. No React,
// so `npm test` runs it.

/** A moment's local day: `2027-01-20`. */
export const dayKey = (d: Date): string => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;

/** `January 20`, with the year when it isn't this one. Read as a local day, never as midnight UTC. */
export function dayWords(key: string, now = new Date()): string {
  const [y, m, d] = key.split("-").map(Number);
  return new Date(y, m - 1, d).toLocaleDateString("en-US", { month: "long", day: "numeric", ...(y !== now.getFullYear() && { year: "numeric" }) });
}
