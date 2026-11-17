// Course corrections' sample (Stage L item L3.7), for the browser build: the six corrections the
// Figma frame SY-51 draws. Its case (mock/cases.ts says how they work):
//   corrections:none   Synapse hasn't corrected anything yet
import type { Patch } from "@/mock/cases";
import type { Correction } from "@/generated/Correction";
import type { CorrectionsView } from "@/generated/CorrectionsView";

/** A local time, `back` days before today, as the service writes it. */
const at = (back: number, h: number, m: number) => {
  const d = new Date();
  d.setDate(d.getDate() - back);
  d.setHours(h, m, 0, 0);
  return d.toISOString();
};

const card = (scope: string, changed: string, why: string, todo: string, rule: string) =>
  `## Notices from Synapse\n- ${scope ? `In project ${scope}: ` : ""}${changed} Why: ${why} From now on: ${todo} (rule: ${rule})\n`;

const reader = (session: string, surface: string, when: string) => ({ session, surface, at: when });

const c = (over: Partial<Correction> & Pick<Correction, "id" | "at" | "changed" | "rule">): Correction => {
  const why = over.why ?? "It broke the rule named beside it.";
  const todo = over.do ?? "Follow the rule when you write here.";
  const scope = over.scope ?? "workspace";
  const project = scope.startsWith("project:") ? scope.slice(8) : "";
  const text = card(project, over.changed, why, todo, over.rule);
  return {
    proposal: `0${over.id.slice(-2)}-correction`, state: "applied", title: over.changed, why, do: todo, scope, paths: [],
    card: text, tokens: Math.ceil(text.length / 4), read_by: [], directions: "current", follow_up: null, change: `sy-${over.id}`, ...over,
  };
};

const corrections: CorrectionsView = {
  corrections: [
    c({
      id: "c-01", at: at(0, 18, 41), title: "Move 2 notes to 08-knowledge", changed: "Moved 2 notes from 26-synapse to knowledge/",
      why: "Lessons that outlast a project belong in 08-knowledge.", do: "Save lessons there, and ask directions(\"figma\") to find them.",
      rule: "Routing map, workspace-ontology.md", scope: "project:26-synapse", directions: "updated", follow_up: "008-update-the-directions",
      paths: ["08-knowledge/figma/plugin-api-gotchas.md", "08-knowledge/type/geist-pairing.md"],
    }),
    c({ id: "c-02", at: at(0, 11, 5), changed: "Fixed 3 dead links in close-out", rule: "Every link resolves", read_by: [reader("s-41", "Claude Code", at(0, 12, 2)), reader("s-42", "Codex", at(0, 13, 30))] }),
    c({ id: "c-03", at: at(3, 16, 20), changed: "Split the 29-unicron baton at 14 KB", rule: "Batons stay under 12 KB", scope: "project:26-synapse", read_by: [reader("s-38", "Cursor", at(2, 9, 0))] }),
    c({ id: "c-04", at: at(4, 9, 12), changed: "Added directions for the Warpcore deploy script", rule: "Everything has directions", directions: "updated",
      read_by: [reader("s-30", "Claude Code", at(4, 10, 0)), reader("s-31", "Codex", at(4, 11, 0)), reader("s-33", "Cursor", at(3, 8, 0))] }),
    c({ id: "c-05", at: at(5, 14, 47), changed: "Rewrote a session-end step that skipped checks", rule: "Writes run the validators",
      read_by: [reader("s-22", "Claude Code", at(5, 15, 0)), reader("s-23", "Codex", at(5, 16, 0))] }),
    c({ id: "c-06", at: at(6, 8, 30), changed: "Moved a 28-lockdown decision into decisions.md", rule: "Decisions live in one file", read_by: [reader("s-12", "Claude Code", at(6, 9, 0))] }),
  ],
};

export const patch: Patch = (method, _params, answer, sampleCase) => {
  if (method === "corrections") return sampleCase === "corrections:none" ? { corrections: [] } : corrections;
  return answer;
};
