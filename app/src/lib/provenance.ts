// Where an adopted or combined item came from, and taking an adoption back (Stage L item L2.6,
// plan 18 §4.5). The service's methods are `adopt_provenance` (read only) and `adopt_revert`.
// The answer is read from `sources.lock` and the change ledger; the engine is
// `sy_write::provenance`. These are the plain parts the item views show, checked by `npm test`.

/** An item reference in the lock (`common.schema.json` `itemRef`). */
export type ItemRef = { source: string; path: string; kind?: string; name?: string };

/** The copy against its pin. */
export type Pin =
  | { state: "matches" }
  | { state: "differs"; found: string }
  | { state: "missing" }
  | { state: "linked" }
  | { state: "unreadable"; error: string };

/** `sy_write::provenance::Provenance`. */
export type Provenance = {
  source: string;
  item: string;
  name?: string;
  kind: string;
  mode: "copy" | "link";
  path?: string;
  location?: string;
  connected: boolean;
  commit?: string;
  version?: string;
  hash: string;
  licence: string;
  adopted: string;
  combined_from?: { item: ItemRef; commit?: string; hash?: string }[];
  pin: Pin;
  change?: { id: string; ts?: string; origin?: string; closed?: { verdict: string; ts: string; by: string } };
};

/** `adopt_provenance {source, item}` or `{path}`. */
export type ProvenanceAnswer = { provenance: Provenance | null };

/** `adopt_revert {source, item}`: the proposal that adopted it, now undone. */
export type Reverted = { proposal: { id: string; title: string; state: string; written: string[] } };

const short = (hash: string) => {
  const hex = hash.replace(/^sha256:/, "");
  return hex.length >= 8 ? `sha256 ${hex.slice(0, 4)}…${hex.slice(-4)}` : hash;
};

/** The pin's state in a word or two. */
export function pinState(p: Pin): string {
  switch (p.state) {
    case "matches":
      return "Matches its pin";
    case "differs":
      return "Edited since";
    case "missing":
      return "Missing";
    case "linked":
      return "Read in place";
    case "unreadable":
      return "Can't be read";
  }
}

/** One row of the "Where it came from" table. */
export type ProvenanceRow = { label: string; value: string };

/** The rows an item view shows for an adopted or combined item. */
export function provenanceRows(p: Provenance): ProvenanceRow[] {
  const rows: ProvenanceRow[] = [];
  rows.push({ label: "Source", value: p.connected ? `${p.source} · ${p.location ?? ""}`.replace(/ · $/, "") : `${p.source} · disconnected` });
  if (p.combined_from?.length) {
    rows.push({ label: "Combined from", value: p.combined_from.map((m) => `${m.item.source}/${m.item.path}`).join(", ") });
  }
  rows.push({ label: "Pinned to", value: [p.commit ? p.commit.slice(0, 7) : p.version ? `version ${p.version}` : null, short(p.hash)].filter(Boolean).join(" · ") });
  rows.push({ label: "Licence", value: p.licence === "NONE" ? "No licence" : p.licence === "NOASSERTION" ? "Unknown licence" : p.licence });
  rows.push({ label: p.combined_from?.length ? "Combined" : "Adopted", value: p.adopted });
  rows.push({ label: "Copy", value: pinState(p.pin) });
  if (p.change) rows.push({ label: "Change record", value: p.change.closed ? `${p.change.id} · closed ${p.change.closed.ts.slice(0, 10)}` : p.change.id });
  return rows;
}

/** Whether the item can be reverted from here: anything in the lock can be asked; the service refuses what it can't take back. */
export function canRevert(p: Provenance): boolean {
  return !p.change?.closed;
}
