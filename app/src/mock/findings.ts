// Findings and the weekly digest's sample (Stage L item L7.2), for the browser build: the week the
// Figma frames SY-50 and SY-55 draw. Its cases (mock/cases.ts says how they work):
//   findings:none     the lint found nothing, and the first digest isn't out yet
import type { Patch } from "@/mock/cases";
import type { Digest } from "@/generated/Digest";
import type { DigestView } from "@/generated/DigestView";
import type { Finding } from "@/generated/Finding";
import type { FindingsView } from "@/generated/FindingsView";

/** A local time on a day of November 2026, as the service writes it. */
const at = (day: number, h = 7, m = 0) => new Date(2026, 10, day, h, m).toISOString();

const f = (over: Partial<Finding> & Pick<Finding, "key" | "check" | "area" | "summary">): Finding => ({
  live: false, severity: "low", fix: "", fix_kind: "edit", nodes: [], count: 1, rule: null, ask: false, since: at(14), alerted: false, ...over,
});

const live: Finding[] = [
  f({
    key: "links.resolve:03-skills/figma-use/SKILL.md", check: "links.resolve", area: "workspace", live: true, severity: "high", alerted: true,
    summary: "figma-use links to a file that moved", fix: "Point the link at the file's new place.", nodes: ["03-skills/figma-use/SKILL.md"],
  }),
  f({
    key: "facts.disagree:AGENTS.md|01-frameworks/08-workspace-contribution-framework.md", check: "facts.disagree", area: "knowledge", live: true, severity: "medium", alerted: true,
    summary: "Two notes disagree on the baton size limit", fix: "Settle which limit holds.", nodes: ["AGENTS.md", "01-frameworks/08-workspace-contribution-framework.md"], count: 2,
  }),
];

const digest: Finding[] = [
  f({
    key: "batons.size:07-projects/26-synapse/SESSION-STATE.md", check: "batons.size", area: "projects", summary: "7 batons over 12 KB", fix_kind: "mechanical",
    fix: "Move older history to history/.", nodes: ["07-projects/26-synapse/SESSION-STATE.md", "07-projects/29-unicron/SESSION-STATE.md"], count: 7, rule: "layout:07-projects/*/SESSION-STATE.md", ask: true,
  }),
  f({ key: "summaries.fresh:08-knowledge", check: "summaries.fresh", area: "workspace", summary: "9 summaries out of date", fix_kind: "mechanical", nodes: ["08-knowledge/SUMMARIES.md", "03-skills/SUMMARIES.md"], count: 9 }),
  f({ key: "links.orphan:08-knowledge/a.md", check: "links.orphan", area: "knowledge", summary: "2 notes nothing links to", nodes: ["08-knowledge/a.md", "08-knowledge/b.md"], count: 2 }),
];

const findings: FindingsView = {
  live, digest, all_live: false, last_lint: at(16), next_lint: at(17), next_digest: at(23), open: 5, open_last_digest: 11, reached_live: 2,
  quiet: ["sources", "harnesses", "coordination", "devices"],
};

const week = (from: number, to: number, over: Partial<Digest>): Digest => ({
  from: at(from), to: at(to), issued: at(to), open: 0, open_before: null, new: [], new_count: 0, cleared: [], cleared_count: 0, live: 0, waiting: 0, ...over,
});

const cleared: Finding[] = [
  f({ key: "links.resolve:03-skills/a/SKILL.md", check: "links.resolve", area: "workspace", live: true, summary: "3 links went nowhere", count: 3 }),
  f({ key: "batons.size:07-projects/18/SESSION-STATE.md", check: "batons.size", area: "projects", summary: "A baton over 12 KB was split" }),
];

const digests: DigestView = {
  week: { ...week(16, 23, { open: 5, open_before: 6, new: [live[0]], new_count: 1, live: 1, waiting: 3 }), issued: null },
  digests: [
    week(9, 16, { open: 6, open_before: 11, new: [live[1], digest[1]], new_count: 2, cleared, cleared_count: 7, live: 2, waiting: 3 }),
    week(2, 9, { open: 11, open_before: 14, new_count: 4, cleared_count: 7, live: 1, waiting: 1 }),
    { ...week(26, 2, { open: 14, new_count: 14 }), from: new Date(2026, 9, 26, 7).toISOString() },
  ],
};

export const patch: Patch = (method, _params, answer, sampleCase) => {
  if (method === "findings")
    return sampleCase === "findings:none" ? { ...findings, live: [], digest: [], open: 0, open_last_digest: null, reached_live: 0, quiet: [...findings.quiet, "workspace", "knowledge", "projects"] } : findings;
  if (method === "digest") return sampleCase === "findings:none" ? { week: { ...digests.week, new: [], new_count: 0, live: 0, open: 0, open_before: null, waiting: 0 }, digests: [] } : digests;
  return answer;
};
