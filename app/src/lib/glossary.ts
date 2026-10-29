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
} as const;

export type TermId = keyof typeof GLOSSARY;
