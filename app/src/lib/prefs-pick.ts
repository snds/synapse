/**
 * The preferences question's choice, setting by setting (D149, Y-04; Sean, 2026-11-21: "accepting
 * these settings says to me that my entire app will be in German"). Each setting the workspace
 * brought is a row the person switches on to take; everything left off keeps the app's own. The
 * button names what will happen, and closing the dialog keeps the app's settings.
 */
import { entryAt, type BackupChoice, type PrefEntry, type Place } from "./prefs.ts";
import { valueWords } from "./prefs-words.ts";

/** A row's id: its key and scope. */
export const placeId = (e: Place) => `${e.key}:${e.scope.kind}:${"id" in e.scope ? e.scope.id : ""}`;

/** What `prefs_choose` is sent for the rows taken: nothing taken keeps the app's list. */
export function answerOf(shown: PrefEntry[], taken: Set<string>): { choice: BackupChoice; take: Place[] } {
  const take = shown.filter((e) => taken.has(placeId(e))).map((e) => ({ key: e.key, scope: e.scope }));
  return take.length === 0 ? { choice: "app", take: [] } : { choice: "pick", take };
}

/** The button's words: what pressing it does, never just "Use these". */
export function buttonWords(taken: number): string {
  if (taken === 0) return "Keep my settings";
  return `Use ${taken} ${taken === 1 ? "setting" : "settings"} from the workspace`;
}

/** The toast after the answer. */
export function doneWords(taken: number, name: string): string {
  return taken === 0 ? `Kept your settings for ${name}` : `Using ${taken} of ${name}'s settings; the rest stay yours`;
}

/** The app's own value at a row's key and scope, as words: "Not set" when it has none (the app's default applies). */
export function yoursWords(app: PrefEntry[], e: PrefEntry): string {
  const mine = entryAt(app, e.key, e.scope);
  return mine ? valueWords(e.key, mine.value) : "Not set";
}

/** The quick choices above the rows: which rows each switches on. */
export function preset(kind: "none" | "missing" | "all", missing: PrefEntry[], changed: PrefEntry[]): Set<string> {
  if (kind === "none") return new Set();
  return new Set((kind === "missing" ? missing : [...missing, ...changed]).map(placeId));
}
