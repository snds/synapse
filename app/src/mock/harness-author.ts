// Making, editing and retiring a harness in a plain browser (L4.6, SY-44): the chat asks what
// "strict" means first, then drafts SY-44's spec review (3 reads, 2 steps, 3 gates, 2 gaps) after
// a couple of seconds, as a real run does. Gaps fill or are accepted; Save leaves a proposal.
import type { HarnessAuthoring } from "../generated/HarnessAuthoring.ts";
import type { HarnessDraftGap } from "../generated/HarnessDraftGap.ts";
import type { HarnessDraftView } from "../generated/HarnessDraftView.ts";
import type { HarnessForm } from "../generated/HarnessForm.ts";
import type { SavedProposal } from "../lib/engine.ts";

type Planned = { a: HarnessAuthoring; until: number; draftOnDone: boolean; asked: boolean };
const all = new Map<string, Planned>();
let counter = 0;

const SPEC_FORM: HarnessForm = {
  id: "product.spec-review", title: "Spec review", summary: "A product spec reviewed strictly: goals and non-goals, a success metric, and a source for every claim.",
  domain: "product", area: "product", output: "spec-review", kind: "output", triggers: ["review my spec", "spec review"], terms: ["product specs"], retry_cap: 3,
  gates: [
    { id: "c1", level: "must", statement: "The spec has a goals section and a non-goals section.", why: "", decided: "person", by: "owner", reads: [{ kind: "skills", words: ["write spec"] }] },
    { id: "c2", level: "must", statement: "The spec names a success metric.", why: "", decided: "person", by: "owner", reads: [] },
    { id: "c3", level: "must", statement: "Every claim in the spec cites its source.", why: "", decided: "check", by: "spec.citations", reads: [] },
  ],
};

function gaps(states: Record<string, HarnessDraftGap["state"]>, fills: Record<string, string>): HarnessDraftGap[] {
  const g = (n: number, key: string, title: string, fill: string, action: string, own_file: string | null, node: string): HarnessDraftGap => ({
    n, key, title, fill, action, own_file, node, state: fills[key] ? "filling" : (states[key] ?? "open"), proposal: fills[key] ?? null,
  });
  return [
    g(1, "knowledge:spec-template", "spec template", "Draft one from the specs you've already written in 26-synapse.", "draft", "08-knowledge/product/spec-outline.md", "knowledge"),
    g(2, "tool:spec.citations", "citation check", "Wire sy check spec --citations, which ships with Synapse.", "wire", null, "tool"),
  ];
}

function view(form: HarnessForm, mode: HarnessAuthoring["mode"], states: Record<string, HarnessDraftGap["state"]>, fills: Record<string, string>, reasons: Record<string, string>): HarnessDraftView {
  const gs = gaps(states, fills);
  const open = gs.filter((x) => x.state === "open").length;
  const changes = mode === "edit" && form.retry_cap !== 3
    ? [{ key: "policy:retries", weight: form.retry_cap > 3 ? "loosens" : "tightens", what: `retries before a person is asked: 3 → ${form.retry_cap}`, needs_reason: form.retry_cap > 3, reason: reasons["policy:retries"] ?? null }]
    : [];
  const blocking = [
    ...(open ? [`${open} gap${open === 1 ? "" : "s"} to fill or accept`] : []),
    ...(mode === "edit" && changes.length === 0 ? ["nothing changes yet"] : []),
    ...changes.filter((c) => c.needs_reason && !c.reason).map(() => "1 change to explain"),
  ];
  return {
    id: form.id || `${form.area}.${form.output}`, title: form.title, version: mode === "edit" && changes.length ? 2 : 1, form,
    parts: [
      { part: "read", name: "AGENTS.md", does: "Workspace contract, from snds/workspace", status: "found", gap: null },
      { part: "read", name: "write-spec", does: "Skill, from knowledge-work-plugins", status: "found", gap: null },
      { part: "read", name: "Spec template", does: "Nothing in your workspace yet", status: "gap", gap: 1 },
      { part: "step", name: "Draft the spec", does: "Uses write-spec and the template", status: "ready", gap: null },
      { part: "step", name: "Self-check", does: "Compares the draft to the template", status: "ready", gap: null },
      { part: "gate", name: "Goals and non-goals", does: "Blocks until both sections exist", status: "ready", gap: null },
      { part: "gate", name: "Metrics present", does: "Blocks until a success metric exists", status: "ready", gap: null },
      { part: "gate", name: "Every claim cited", does: "No tool checks claims yet", status: "gap", gap: 2 },
    ],
    gaps: gs, changes, blocking,
  };
}

type Kept = { form: HarnessForm | null; states: Record<string, HarnessDraftGap["state"]>; reasons: Record<string, string> };
const kept = new Map<string, Kept>();

function refresh(p: Planned) {
  const k = kept.get(p.a.id)!;
  p.a = { ...p.a, draft: k.form ? view(k.form, p.a.mode, k.states, p.a.fills, k.reasons) : null };
  if (!p.a.proposal) p.a.state = p.until ? "drafting" : k.form ? "ready" : "empty";
}

function step(p: Planned, now: number): HarnessAuthoring {
  if (!p.until || now < p.until) return p.a;
  p.until = 0;
  const k = kept.get(p.a.id)!;
  const at = new Date().toISOString();
  if (p.draftOnDone) {
    k.form = k.form ?? SPEC_FORM;
    p.a.turns = [...p.a.turns, { who: "agent", agent: "claude-code", at, text: "Drafted on the right: 3 reads, 2 steps, 3 gates. Two parts are missing from your workspace. I've put a way to fill each one under Gaps." }];
  } else {
    p.a.turns = [...p.a.turns, { who: "agent", agent: "claude-code", at, text: "What does strict mean to you? And should a failed check block the spec, or only warn?" }];
  }
  p.a.run = null;
  refresh(p);
  return p.a;
}

function get(id: unknown): Planned {
  const p = all.get(String(id));
  if (!p) throw new Error(`no draft ${String(id)}; start again`);
  return p;
}

function start(mode: HarnessAuthoring["mode"], form: HarnessForm | null): HarnessAuthoring {
  const id = `harness-draft-sample-${++counter}`;
  const a: HarnessAuthoring = { id, mode, state: form ? "ready" : "empty", turns: [], run: null, draft: null, proposal: null, fills: {}, problems: [] };
  const p: Planned = { a, until: 0, draftOnDone: false, asked: false };
  all.set(id, p);
  kept.set(id, { form, states: {}, reasons: {} });
  refresh(p);
  return p.a;
}

/** Answers the `harness_author_*` methods and `harness_retire`; anything else is left to the rest of the sample. */
export function harnessAuthorApi(method: string, params: Record<string, unknown>, proposals: SavedProposal[]): unknown {
  switch (method) {
    case "harness_author_new":
      return start("create", (params.form as HarnessForm | undefined) ?? null);
    case "harness_author_edit": {
      const harness = String(params.harness ?? "");
      if (harness === "workspace.correction") throw new Error("workspace.correction is Synapse's own harness: it changes only by a person's hand");
      return start("edit", { ...SPEC_FORM, id: harness, title: harness });
    }
    case "harness_author_get":
      return step(get(params.draft), Date.now());
    case "harness_author_say": {
      const p = get(params.draft);
      const say = String(params.say ?? "").trim();
      if (!say) throw new Error("say what the harness is for");
      p.a.turns = [...p.a.turns, { who: "you", agent: null, at: new Date().toISOString(), text: say }];
      p.draftOnDone = p.asked || /block|warn|metric|source/i.test(say);
      p.asked = true;
      p.until = Date.now() + 2500;
      p.a.run = `sample-run-${p.a.id}-${p.a.turns.length}`;
      refresh(p);
      return p.a;
    }
    case "harness_author_form": {
      const p = get(params.draft);
      const k = kept.get(p.a.id)!;
      if (params.form) k.form = params.form as HarnessForm;
      if (params.reasons) k.reasons = params.reasons as Record<string, string>;
      refresh(p);
      return p.a;
    }
    case "harness_author_gap": {
      const p = get(params.draft);
      const k = kept.get(p.a.id)!;
      const key = String(params.gap);
      const action = String(params.action);
      if (action === "accept") k.states[key] = "accepted";
      else if (action === "reopen") delete k.states[key];
      else {
        const id = `9${String(proposals.length + 10).padStart(2, "0")}-supply-${key.replace(/[^a-z0-9]+/g, "-")}`;
        proposals.push({
          id, title: `Supply ${key}`, why: `Fills a gap of ${p.a.draft?.id ?? "the draft"}: ${key}.`, created: new Date().toISOString(), state: "proposed",
          files: [key.startsWith("tool:") ? "09-tools/spec-citations/manifest.json" : "08-knowledge/product/spec-template.md"], written: [],
        });
        p.a.fills = { ...p.a.fills, [key]: id };
      }
      refresh(p);
      return p.a;
    }
    case "harness_author_save": {
      const p = get(params.draft);
      const d = p.a.draft;
      if (!d) throw new Error("there's no draft yet");
      if (d.blocking.length) throw new Error(`not yet: ${d.blocking.join("; ")}`);
      const id = `9${String(proposals.length + 10).padStart(2, "0")}-harness-${d.id.replace(/\./g, "-")}`;
      proposals.push({
        id, title: p.a.mode === "edit" ? `Harness ${d.id} v${d.version}: ${d.changes.length} changes` : `New harness ${d.id}: ${d.title}`,
        why: `Makes the harness ${d.id}: ${d.form.gates.length} gates.`, created: new Date().toISOString(), state: "proposed", files: [`harnesses/${d.id}.json`], written: [],
      });
      p.a = { ...p.a, proposal: id, state: "saved" };
      return p.a;
    }
    case "harness_retire": {
      const harness = String(params.harness ?? "");
      if (harness === "workspace.correction") throw new Error("workspace.correction is Synapse's own harness: it changes only by a person's hand");
      const id = `9${String(proposals.length + 10).padStart(2, "0")}-retire-${harness.replace(/\./g, "-")}`;
      proposals.push({
        id, title: `Retire harness ${harness}`, why: `Moves harnesses/${harness}.json to the archive: ${String(params.reason ?? "")}.`, created: new Date().toISOString(), state: "proposed",
        files: [`harnesses/${harness}.json`, `_archive/harnesses/${harness}.json`, "_archive/ARCHIVE-LOG.md"], written: [],
      });
      return { proposal: id };
    }
    default:
      return undefined;
  }
}
