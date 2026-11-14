/**
 * The app's own words, in plain language, for hover help (Sean's review of the Harnesses screen,
 * 2026-10-28: "Needs a person", "ship mode" and the attempt count meant nothing on their own). One
 * list, so every screen explains a word the same way; the Harnesses screen lists them all at its foot.
 */
export const GLOSSARY = {
  harness: {
    term: "Harness",
    means: "What good work looks like for one kind of task: the criteria a result has to meet, and the guidance an agent loads to meet them.",
  },
  criterion: {
    term: "Criterion",
    means: "One thing a result must or must not do. A check, a judge or you decides it.",
  },
  run: {
    term: "Run",
    means: "One piece of an agent's work, checked against a harness. Its verdict is the latest check.",
  },
  attempt: {
    term: "Attempt",
    means: "How many times the run has been checked. After a fail the agent fixes what failed and tries again, up to the harness's limit.",
  },
  "ship-mode": {
    term: "Ship mode",
    means: "The work can't be handed over until every criterion passes or you decide it. In explore mode the gate only reports.",
  },
  "explore-mode": {
    term: "Explore mode",
    means: "The gate reports what passed and failed but doesn't hold the work back.",
  },
  "needs-a-person": {
    term: "Needs a person",
    means: "A criterion only you can decide is waiting. Open the run and decide it; nothing else can.",
  },
  "harness-changed": {
    term: "Harness changed",
    means: "The harness this run was checked against isn't the version a review approved. The gate won't pass it, whatever anyone decides, until the change is reviewed.",
  },
  supplied: {
    term: "Supplied",
    means: "How much of the guidance this harness asks for exists in this workspace: the skills and knowledge an agent loads. Below 100% the agent gets less help. It isn't a failure and blocks nothing.",
  },
  measured: {
    term: "Measured",
    means: "A check reads the run's evidence and decides on its own.",
  },
  judged: {
    term: "Judged",
    means: "A model reviews the evidence. Shown for now, not counted, until judges are calibrated.",
  },
  person: {
    term: "Decided by you",
    means: "Only you can decide this criterion. The gate waits for your call.",
  },
  "not-counted": {
    term: "Not counted",
    means: "Shown for information. It doesn't change the run's verdict.",
  },
  "trusted-tool": {
    term: "Trusted tool",
    means: "A workspace tool you approved to decide the checks it implements. Any edit to it withdraws the trust until you approve it again.",
  },
  evidence: {
    term: "Evidence",
    means: "The files an agent hands the gate for a run: captures, reports, what it inferred. Checks read only these.",
  },
  checker: {
    term: "Checker",
    means: "A script or a judge that decides one criterion of a harness. It counts only once you trust it, and it loses that trust when its file changes.",
  },
  gate: {
    term: "Gate",
    means: "The check an agent's work passes before it is handed over: every criterion of the harness, each by its checker or by you.",
  },
  upkeep: {
    term: "Upkeep",
    means: "How the workspace works inside: a baton's size, a layout rule, a tool's manifest. The app looks after these; there is nothing for you to do.",
  },
  baton: {
    term: "Baton",
    means: "A project's hand-off note: where the work stands and what comes next, so the next person or agent picks up exactly there.",
  },
  "memory-tier": {
    term: "Memory tier",
    means: "How far back a note reaches: current is read every session, recent when the question is about lately, long-term only when asked.",
  },
} as const;

export type TermId = keyof typeof GLOSSARY;
