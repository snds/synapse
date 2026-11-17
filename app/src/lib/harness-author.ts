// Making, editing and retiring a harness (Stage L L4.6, SY-44): the words the page shows and the
// form's plain edits. Plain functions, so `npm test` checks them with no browser.
import type { HarnessAuthoring } from "../generated/HarnessAuthoring.ts";
import type { HarnessDraftGap } from "../generated/HarnessDraftGap.ts";
import type { HarnessDraftPart } from "../generated/HarnessDraftPart.ts";
import type { HarnessEditChange } from "../generated/HarnessEditChange.ts";
import type { HarnessForm } from "../generated/HarnessForm.ts";
import type { HarnessFormGate } from "../generated/HarnessFormGate.ts";

export type { HarnessAuthoring, HarnessDraftGap, HarnessDraftPart, HarnessEditChange, HarnessForm, HarnessFormGate };

/** Synapse's own harness: never made, edited or retired from the app (L1.4). */
export const OWN_HARNESS = "workspace.correction";

/** A count as the section headers show it: three digits ("008"). */
export function folio(n: number): string {
  return String(n).padStart(3, "0");
}

/** The page's overline: "Harnesses // New", or "Harnesses // Edit // v3". */
export function overline(a: Pick<HarnessAuthoring, "mode" | "draft">): string {
  if (a.mode === "edit") return `Harnesses // Edit${a.draft ? ` // v${a.draft.version}` : ""}`;
  return "Harnesses // New";
}

/** The page's title: "New harness: Spec review", "Edit harness: A research finding". */
export function pageTitle(a: Pick<HarnessAuthoring, "mode" | "draft">): string {
  const what = a.mode === "edit" ? "Edit harness" : "New harness";
  return a.draft?.title ? `${what}: ${a.draft.title}` : what;
}

/** The plain sentence under the title: where the draft came from and that nothing is saved. */
export function subtitle(a: Pick<HarnessAuthoring, "mode" | "state" | "turns">): string {
  if (a.state === "saved") return "Saved as a proposal. Nothing changes until you apply it.";
  if (a.state === "drafting") return "The agent is drafting. Nothing is saved.";
  if (a.state === "empty") return "Say what it's for in the chat, or fill in the form.";
  const from = a.mode === "edit" ? "Your changes" : a.turns.length ? "Drafted from your chat" : "Drafted from the form";
  return `${from}. Not saved until you approve it.`;
}

/** The chat's scope line: "New harness (draft)", or the harness being edited. */
export function chatScope(a: Pick<HarnessAuthoring, "mode" | "draft">): string {
  return a.mode === "edit" && a.draft ? `${a.draft.id} (edit)` : "New harness (draft)";
}

/** An agent turn's meta line: "Synapse // Claude Code", from the agent app's family. */
export function agentMeta(agent: string | null): string {
  const names: Record<string, string> = { "claude-code": "Claude Code", codex: "Codex", ollama: "Ollama", "agent-sdk": "Agent SDK" };
  if (!agent) return "Synapse";
  return `Synapse // ${names[agent] ?? agent.replace(/-/g, " ")}`;
}

/** A part's word in the table's first column. */
export function partWord(p: Pick<HarnessDraftPart, "part">): string {
  return p.part === "read" ? "Read" : p.part === "step" ? "Step" : "Gate";
}

/** A part's status: "Found", "Ready", "Gap 1", "Per task". */
export function statusWord(p: Pick<HarnessDraftPart, "status" | "gap">): string {
  switch (p.status) {
    case "found":
      return "Found";
    case "ready":
      return "Ready";
    case "gap":
      return p.gap ? `Gap ${p.gap}` : "Gap";
    case "per-task":
      return "Per task";
    case "per-project":
      return "Per project";
    default:
      return p.status;
  }
}

/** How many reads, steps and gates: "3 reads, 2 steps, 3 gates". */
export function partCounts(parts: Pick<HarnessDraftPart, "part">[]): string {
  const n = (k: string) => parts.filter((p) => p.part === k).length;
  const say = (c: number, one: string) => `${c} ${one}${c === 1 ? "" : "s"}`;
  return `${say(n("read"), "read")}, ${say(n("step"), "step")}, ${say(n("gate"), "gate")}`;
}

/** A gap's heading: "Gap 1 // Spec template". */
export function gapTitle(g: Pick<HarnessDraftGap, "n" | "title">): string {
  const t = g.title.trim();
  return `Gap ${g.n} // ${t ? t[0].toLocaleUpperCase() + t.slice(1) : "Unnamed"}`;
}

/** A gap's two buttons: the fill first, then a file you have or accepting it. */
export function gapActions(g: Pick<HarnessDraftGap, "action" | "own_file" | "state">): { action: "fill" | "own" | "accept" | "reopen"; label: string }[] {
  if (g.state === "filling") return [];
  if (g.state === "accepted") return [{ action: "reopen", label: "Undo accept" }];
  const out: { action: "fill" | "own" | "accept" | "reopen"; label: string }[] = [];
  if (g.action === "draft") out.push({ action: "fill", label: "Draft it" });
  if (g.action === "wire") out.push({ action: "fill", label: "Wire it" });
  if (g.own_file) out.push({ action: "own", label: "Use my own file" });
  if (out.length < 2) out.push({ action: "accept", label: "Accept the gap" });
  return out;
}

/** Where a gap stands, in a word, once it isn't open. */
export function gapState(g: Pick<HarnessDraftGap, "state">): string | null {
  return g.state === "filling" ? "Proposed" : g.state === "accepted" ? "Accepted" : null;
}

/** An edit's change, as one line: what it does to the gate. */
export function weightWord(c: Pick<HarnessEditChange, "weight">): string {
  switch (c.weight) {
    case "tightens":
      return "Tightens";
    case "loosens":
      return "Loosens";
    case "meaning":
      return "Changes meaning";
    default:
      return "No effect on the gate";
  }
}

/** Why Save is off, in one line; null when it can be saved. */
export function saveBlocked(a: Pick<HarnessAuthoring, "state" | "draft">): string | null {
  if (a.state === "saved") return "Saved";
  if (a.state === "drafting") return "The agent is drafting";
  if (!a.draft) return "Nothing drafted yet";
  return a.draft.blocking.length ? a.draft.blocking.join("; ") : null;
}

/** A blank form for a new harness, with one gate to fill. */
export function blankForm(): HarnessForm {
  return {
    id: "", title: "", summary: "", domain: "", area: "", output: "", kind: "", triggers: [], terms: [], retry_cap: 3,
    gates: [blankGate()],
  };
}

export function blankGate(): HarnessFormGate {
  return { id: "", level: "must", statement: "", why: "", decided: "person", by: "owner", reads: [] };
}

/** A comma list as the form's text field shows it, and back. */
export function listText(words: string[]): string {
  return words.join(", ");
}

export function listOf(text: string): string[] {
  return text.split(",").map((w) => w.trim()).filter(Boolean);
}

/** The form with one gate changed. */
export function withGate(f: HarnessForm, i: number, change: Partial<HarnessFormGate>): HarnessForm {
  return { ...f, gates: f.gates.map((g, n) => (n === i ? { ...g, ...change } : g)) };
}

/** The form without one gate. A harness keeps at least one, so the last is never removed. */
export function withoutGate(f: HarnessForm, i: number): HarnessForm {
  return f.gates.length <= 1 ? f : { ...f, gates: f.gates.filter((_, n) => n !== i) };
}

/** The words a gate's reads show in its field: "skills: write spec; knowledge: specs". */
export function readsText(g: Pick<HarnessFormGate, "reads">): string {
  return g.reads.map((r) => `${r.kind}: ${r.words.join(", ")}`).join("; ");
}

const READ_KINDS = ["hub", "skills", "foundation", "knowledge", "framework", "reference", "intent", "values"];

/** A gate's reads from its field; a part with no known kind reads as skills on its words. */
export function readsOf(text: string): HarnessFormGate["reads"] {
  return text
    .split(";")
    .map((part) => part.trim())
    .filter(Boolean)
    .map((part) => {
      const at = part.indexOf(":");
      const kind = at > 0 ? part.slice(0, at).trim().toLowerCase() : "";
      return READ_KINDS.includes(kind) ? { kind, words: listOf(part.slice(at + 1)) } : { kind: "skills", words: listOf(part) };
    });
}

/** Whether the catalog offers to edit or retire a harness. Synapse's own is never offered. */
export function canEdit(e: { id: string; problem: string | null; used: boolean }): boolean {
  return e.id !== OWN_HARNESS && !e.problem && e.used;
}

export function canRetire(e: { id: string; origin: { kind: string } }): boolean {
  return e.id !== OWN_HARNESS && e.origin.kind === "workspace";
}
