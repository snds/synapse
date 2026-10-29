import type { Harnesses } from "@/lib/harnesses";

/** Sample data for the Harnesses screen in a plain browser: the shapes the service's `harnesses` method returns. */
export const sampleHarnesses: Harnesses = {
  harnesses: [
    {
      id: "research.finding", title: "A research finding", version: 2, domain: "research", source: "harnesses/research.finding.json", reviewed: true,
      coverage: { resolved: 6, gaps: 0, task_bound: 1, project_bound: 0, supply_resolution: 1, unsupplied: [] },
      criteria: [
        { id: "c1", level: "must", statement: "Every claim cites a source, and every cited source resolves.", class: "measured", check: "research.citations-resolve", built: true, counts: true, gaps: [] },
        { id: "c4", level: "must-not", statement: "No quote runs longer than 20 words.", class: "measured", check: "research.quote-length", built: true, counts: true, gaps: [] },
        { id: "c5", level: "must", statement: "Each claim is supported by the source it cites.", class: "judged", check: "a judge", built: false, counts: false, gaps: [] },
      ],
    },
    {
      id: "ui.screen", title: "A UI screen", version: 1, domain: "design", source: "the library", reviewed: true,
      coverage: { resolved: 12, gaps: 1, task_bound: 0, project_bound: 2, supply_resolution: 12 / 13, unsupplied: [] },
      criteria: [
        { id: "c3", level: "must", statement: "Text meets APCA Bronze: Lc 75 under 16 px, Lc 60 at 16 px and above.", class: "measured", check: "a11y.contrast-apca", built: true, counts: true, gaps: [] },
        { id: "c5", level: "must", statement: "Every state the screen can be in is drawn: empty, loading, error and full.", class: "measured", check: "ux.state-matrix", built: true, counts: true, gaps: ["no knowledge with these triggers here"] },
      ],
    },
    {
      id: "visual-qa.literal", title: "A literal visual QA pass", version: 1, domain: "design", source: "the library", reviewed: true,
      coverage: { resolved: 7, gaps: 1, task_bound: 0, project_bound: 0, supply_resolution: 7 / 8, unsupplied: ["c3"] },
      criteria: [
        { id: "c2", level: "must", statement: "Every region matches the reference within the threshold scouted from the reference itself.", class: "measured", check: "vqa.literal-diff", built: false, counts: false, gaps: [] },
        { id: "c5", level: "must-not", statement: "No difference is waved through as expected without the owner's sign-off.", class: "person", check: "the owner", built: true, counts: true, gaps: [] },
      ],
    },
  ],
  runs: [
    {
      run: "run-16bd0e9138a5d168", harness: "research.finding", task: "summarize skeleton screen research", attempts: 1, result: "pass", blocked: null,
      at: "2026-10-23T03:31:02Z", mode: "ship", proposals: [], decisions: {},
      criteria: [
        { id: "c1", level: "must", class: "measured", result: "pass", counted: true },
        { id: "c4", level: "must-not", class: "measured", result: "pass", counted: true },
        { id: "c5", level: "must", class: "judged", result: "not-run", counted: false, note: "judges run in H4; shown, not counted" },
      ],
    },
    {
      run: "run-301fe9de61dda3ad", harness: "research.finding", task: "summarize skeleton screen research", attempts: 4, result: "blocked",
      blocked: { reason: "needs-person", note: "harness research.finding changed during run-301fe9de61dda3ad: hash 072da93b3215 at the start, cb59252345c6 now" },
      at: "2026-10-23T03:31:10Z", mode: "ship", proposals: ["001-harness-research-finding-v2-chan"], decisions: {},
      criteria: [{ id: "c4", level: "must-not", class: "measured", result: "not-run", counted: false, note: "not run: the harness isn't the reviewed one" }],
    },
    {
      run: "run-98163414cc31b57a", harness: "visual-qa.literal", task: "check the settings screen against the reference", attempts: 1, result: "blocked",
      blocked: { reason: "needs-person", note: "a person decides c2, c3, c4, c5" },
      at: "2026-10-23T02:58:00Z", mode: "ship", proposals: [], decisions: {},
      criteria: [
        { id: "c1", level: "must", class: "measured", result: "pass", counted: true },
        { id: "c2", level: "must", class: "measured", result: "not-run", counted: false, note: "no built-in check `vqa.literal-diff` here yet; a person decides" },
        { id: "c5", level: "must-not", class: "person", result: "not-run", counted: true, note: "waits for the owner's decision" },
      ],
    },
  ],
  surfaces: [
    { surface: "claude-code", label: "Claude Code", mechanism: "stop-hook", can_block: true, note: "a stop hook gates the session's run; a fail keeps the agent working" },
    { surface: "cursor", label: "Cursor", mechanism: "mcp", can_block: false, note: "can't block yet: the agent calls harness_gate through the MCP server; a stop gate in this app's own hook format is later work; CI is the floor" },
    { surface: "aider", label: "Aider", mechanism: "rules", can_block: false, note: "can't block here: the rules block asks the agent to run the gate; CI is the floor" },
  ],
  checks: [
    { id: "research.quote-length", rule: "No quote runs longer than the threshold in words.", reads: ["finding"], planted: 1, ok: true, problems: [] },
    { id: "a11y.contrast-apca", rule: "Text meets APCA Bronze: Lc 75 under 16 px, Lc 60 at 16 px and above.", reads: ["contrast-report"], planted: 2, ok: true, problems: [] },
  ],
  tools: [
    { tool: "vqa", implements: ["vqa.literal-diff", "vqa.planted-defect"], hash: "05d6115fb823c1d0a6b1e0f3a9d2c4b5e6f708192a3b4c5d6e7f8091a2b3c4d5", trusted: false, trusted_by: null, why: "Merged, but not checked yet: checking replays its self-test twice against its lock." },
    { tool: "research-check", implements: ["research.depth", "research.retro"], hash: "27da09e3278c0a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293", trusted: true, trusted_by: "you", why: "You approved this version." },
  ],
  proposals: [],
};
