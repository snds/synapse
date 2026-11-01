import type { Harnesses, WorkspaceCheck } from "@/lib/harnesses";

/**
 * Sample data for the Harnesses screen in a plain browser: the shapes the service's `harnesses`
 * method returns. Rebuilt on 2026-10-28 from real `sy harness` output (round 3, R4 f7): the three
 * library harnesses as `sy harness resolve` and `coverage` saw them in `corpus/t2/researcher`, and
 * three runs the gate wrote there: a pass, a run whose harness was edited outside review
 * (`blocked: harness-changed`), and a visual QA pass held for a person. Two of that run's notes
 * say what the gate says when vqa is installed but not trusted, as it is below; the changed run
 * names the proposal that would carry its change, which Health's fixes list too.
 */
export const sampleHarnesses: Harnesses = {
  harnesses: [
    {
      "id": "research.finding",
      "title": "A research finding",
      "version": 1,
      "domain": "research",
      "source": "the library",
      "reviewed": true,
      "coverage": {
        "resolved": 2,
        "gaps": 4,
        "task_bound": 1,
        "project_bound": 0,
        "supply_resolution": 0.3333333333333333,
        "unsupplied": [
          "c2",
          "c3",
          "c4"
        ]
      },
      "criteria": [
        {
          "id": "c1",
          "level": "must",
          "statement": "Every claim cites a source, and every cited source resolves.",
          "class": "measured",
          "check": "research.citations-resolve",
          "built": true,
          "counts": true,
          "gaps": [
            "no knowledge with these triggers here"
          ]
        },
        {
          "id": "c2",
          "level": "must",
          "statement": "Every source has a date, and every dated claim says as of when.",
          "class": "measured",
          "check": "research.dates",
          "built": true,
          "counts": true,
          "gaps": [
            "no knowledge with these triggers here"
          ]
        },
        {
          "id": "c3",
          "level": "must",
          "statement": "The finding states its confidence: low, medium or high.",
          "class": "measured",
          "check": "research.confidence-stated",
          "built": true,
          "counts": true,
          "gaps": [
            "no framework governs research here"
          ]
        },
        {
          "id": "c4",
          "level": "must-not",
          "statement": "No quote runs longer than 15 words.",
          "class": "measured",
          "check": "research.quote-length",
          "built": true,
          "counts": true,
          "gaps": [
            "no reference on the topic here"
          ]
        },
        {
          "id": "c5",
          "level": "must",
          "statement": "Each claim is supported by the source it cites.",
          "class": "judged",
          "check": "a judge",
          "built": false,
          "counts": false,
          "gaps": []
        },
        {
          "id": "c6",
          "level": "should",
          "statement": "A finding that changes a decision names the decision it changes.",
          "class": "unbound",
          "check": "No check yet: it needs the decision log in the model (H2).",
          "built": false,
          "counts": false,
          "gaps": []
        }
      ]
    },
    {
      "id": "ui.screen",
      "title": "A UI screen",
      "version": 1,
      "domain": "design",
      "source": "the library",
      "reviewed": true,
      "coverage": {
        "resolved": 0,
        "gaps": 13,
        "task_bound": 0,
        "project_bound": 2,
        "supply_resolution": 0.0,
        "unsupplied": [
          "c1",
          "c2",
          "c3",
          "c4",
          "c5",
          "c6",
          "c7"
        ]
      },
      "criteria": [
        {
          "id": "c1",
          "level": "must",
          "statement": "The screen is built from the target system's components, not hand-drawn lookalikes.",
          "class": "measured",
          "check": "design.library-instances",
          "built": true,
          "counts": true,
          "gaps": [
            "no hub for the ui area here",
            "no knowledge with these triggers here"
          ]
        },
        {
          "id": "c2",
          "level": "must",
          "statement": "Every color, space and type value comes from the target system's tokens.",
          "class": "measured",
          "check": "values.on-token",
          "built": true,
          "counts": true,
          "gaps": [
            "no hub for the ui area here",
            "no knowledge with these triggers here"
          ]
        },
        {
          "id": "c3",
          "level": "must",
          "statement": "Text meets APCA Bronze: Lc 75 under 16 px, Lc 60 at 16 px and above.",
          "class": "measured",
          "check": "a11y.contrast-apca",
          "built": true,
          "counts": true,
          "gaps": [
            "no hub for the ui area here",
            "no knowledge with these triggers here"
          ]
        },
        {
          "id": "c4",
          "level": "must",
          "statement": "The text levels read apart as drawn: each level at least Lc 12 from the next, and none overlapping.",
          "class": "measured",
          "check": "emphasis.drawn-levels",
          "built": true,
          "counts": true,
          "gaps": [
            "no hub for the ui area here",
            "no knowledge with these triggers here"
          ]
        },
        {
          "id": "c5",
          "level": "must",
          "statement": "Every state the screen can be in is drawn: empty, loading, error and full.",
          "class": "measured",
          "check": "ux.state-matrix",
          "built": true,
          "counts": true,
          "gaps": [
            "no hub for the ux area here",
            "no knowledge with these triggers here"
          ]
        },
        {
          "id": "c6",
          "level": "should",
          "statement": "Every control can be reached and used with the keyboard alone.",
          "class": "measured",
          "check": "a11y.keyboard-path",
          "built": true,
          "counts": true,
          "gaps": [
            "no knowledge with these triggers here"
          ]
        },
        {
          "id": "c7",
          "level": "should",
          "statement": "The hierarchy reads in the intended order: what matters most is seen first.",
          "class": "judged",
          "check": "a judge",
          "built": false,
          "counts": false,
          "gaps": [
            "no hub for the ui area here",
            "no framework governs ui here"
          ]
        }
      ]
    },
    {
      "id": "visual-qa.literal",
      "title": "A literal visual match",
      "version": 1,
      "domain": "quality",
      "source": "the library",
      "reviewed": true,
      "coverage": {
        "resolved": 0,
        "gaps": 8,
        "task_bound": 0,
        "project_bound": 0,
        "supply_resolution": 0.0,
        "unsupplied": [
          "c1",
          "c2",
          "c3",
          "c4",
          "c5",
          "c6"
        ]
      },
      "criteria": [
        {
          "id": "c1",
          "level": "must",
          "statement": "The capture is of the build under review, with its provenance: app, build, viewport, theme and time.",
          "class": "measured",
          "check": "capture.provenance",
          "built": true,
          "counts": true,
          "gaps": [
            "no hub for the visual-qa area here",
            "no knowledge with these triggers here"
          ]
        },
        {
          "id": "c2",
          "level": "must",
          "statement": "Every region matches the reference within the threshold scouted from the reference itself.",
          "class": "measured",
          "check": "vqa.literal-diff",
          "built": false,
          "counts": false,
          "gaps": [
            "no hub for the visual-qa area here",
            "no hub for the visual-qa area here"
          ]
        },
        {
          "id": "c3",
          "level": "must",
          "statement": "Text in the capture reads the same as in the reference.",
          "class": "measured",
          "check": "vqa.ocr-match",
          "built": false,
          "counts": false,
          "gaps": [
            "no hub for the visual-qa area here"
          ]
        },
        {
          "id": "c4",
          "level": "must",
          "statement": "The check catches every defect planted in a copy of the reference.",
          "class": "measured",
          "check": "vqa.planted-defect",
          "built": false,
          "counts": false,
          "gaps": [
            "no knowledge with these triggers here"
          ]
        },
        {
          "id": "c5",
          "level": "must-not",
          "statement": "No difference is waved through as expected without the owner's sign-off.",
          "class": "person",
          "check": "the owner",
          "built": true,
          "counts": true,
          "gaps": [
            "no framework governs qa here"
          ]
        },
        {
          "id": "c6",
          "level": "should",
          "statement": "Captures cover light and dark, and the narrowest and widest supported windows.",
          "class": "measured",
          "check": "capture.matrix",
          "built": true,
          "counts": true,
          "gaps": [
            "no hub for the visual-qa area here"
          ]
        }
      ]
    }
  ],
  runs: [
    {
      "run": "run-c517c0ba11a5a24b",
      "project": "07-projects/26-app/SESSION-STATE.md",
      "item": "i-tray",
      "harness": "visual-qa.literal",
      "task": "check the settings screen against the reference",
      "attempts": 1,
      "result": "blocked",
      "blocked": {
        "note": "a person decides c2, c3, c4, c5",
        "reason": "needs-person"
      },
      "at": "2026-10-28T18:57:43-07:00",
      "mode": "ship",
      "criteria": [
        {
          "id": "c1",
          "level": "must",
          "class": "measured",
          "result": "pass",
          "counted": true
        },
        {
          "id": "c2",
          "level": "must",
          "class": "measured",
          "result": "not-run",
          "counted": false,
          "note": "vqa implements `vqa.literal-diff`, but no one trusted it at hash 05d6115fb823 (`sy harness trust-tool`); a person decides"
        },
        {
          "id": "c3",
          "level": "must",
          "class": "measured",
          "result": "not-run",
          "counted": false,
          "note": "no built-in check `vqa.ocr-match` and no workspace tool implements it; a person decides"
        },
        {
          "id": "c4",
          "level": "must",
          "class": "measured",
          "result": "not-run",
          "counted": false,
          "note": "vqa implements `vqa.planted-defect`, but no one trusted it at hash 05d6115fb823 (`sy harness trust-tool`); a person decides"
        },
        {
          "id": "c5",
          "level": "must-not",
          "class": "person",
          "result": "not-run",
          "counted": true,
          "note": "waits for the owner's decision"
        },
        {
          "id": "c6",
          "level": "should",
          "class": "measured",
          "result": "fail",
          "counted": true,
          "note": "no light capture at 390 px; no light capture at 1920 px"
        }
      ],
      "proposals": [],
      "decisions": {}
    },
    {
      "run": "run-b3cac6801d909c63",
      "harness": "research.finding",
      "task": "summarize skeleton screen research",
      "attempts": 2,
      "result": "blocked",
      "blocked": {
        "note": "harness research.finding v2 has hash a0195636611a, which no review approved (reviewed: v1 072da93b3215): edited outside review",
        "reason": "harness-changed"
      },
      "at": "2026-10-28T18:57:34-07:00",
      "mode": "ship",
      "criteria": [
        {
          "id": "c1",
          "level": "must",
          "class": "measured",
          "result": "not-run",
          "counted": false,
          "note": "not run: the harness isn't the reviewed one"
        },
        {
          "id": "c2",
          "level": "must",
          "class": "measured",
          "result": "not-run",
          "counted": false,
          "note": "not run: the harness isn't the reviewed one"
        },
        {
          "id": "c3",
          "level": "must",
          "class": "measured",
          "result": "not-run",
          "counted": false,
          "note": "not run: the harness isn't the reviewed one"
        },
        {
          "id": "c4",
          "level": "must-not",
          "class": "measured",
          "result": "not-run",
          "counted": false,
          "note": "not run: the harness isn't the reviewed one"
        },
        {
          "id": "c5",
          "level": "must",
          "class": "measured",
          "result": "not-run",
          "counted": false,
          "note": "not run: the harness isn't the reviewed one"
        },
        {
          "id": "c6",
          "level": "should",
          "class": "measured",
          "result": "not-run",
          "counted": false,
          "note": "not run: the harness isn't the reviewed one"
        }
      ],
      "proposals": [
        "002-harness-research-finding-v2"
      ],
      "decisions": {}
    },
    {
      "run": "run-23fab5a7ce944d62",
      "harness": "research.finding",
      "task": "summarize skeleton screen research",
      "attempts": 1,
      "result": "pass",
      "blocked": null,
      "at": "2026-10-28T18:57:22-07:00",
      "mode": "ship",
      "criteria": [
        {
          "id": "c1",
          "level": "must",
          "class": "measured",
          "result": "pass",
          "counted": true
        },
        {
          "id": "c2",
          "level": "must",
          "class": "measured",
          "result": "pass",
          "counted": true
        },
        {
          "id": "c3",
          "level": "must",
          "class": "measured",
          "result": "pass",
          "counted": true
        },
        {
          "id": "c4",
          "level": "must-not",
          "class": "measured",
          "result": "pass",
          "counted": true
        },
        {
          "id": "c5",
          "level": "must",
          "class": "judged",
          "result": "not-run",
          "counted": false,
          "note": "a judge decides this once judges are built; shown, not counted"
        },
        {
          "id": "c6",
          "level": "should",
          "class": "unbound",
          "result": "not-run",
          "counted": false,
          "note": "No check yet: it needs the decision log in the model (H2)."
        }
      ],
      "proposals": [],
      "decisions": {}
    }
  ],
  surfaces: [
    { surface: "claude-code", label: "Claude Code", mechanism: "stop-hook", can_block: true, note: "a stop hook gates the session's run; a fail keeps the agent working" },
    { surface: "cursor", label: "Cursor", mechanism: "mcp", can_block: false, note: "can't block yet: the agent calls harness_gate through the MCP server; a stop gate in this app's own hook format is later work; CI is the floor" },
    { surface: "aider", label: "Aider", mechanism: "rules", can_block: false, note: "can't block here: the rules block asks the agent to run the gate; CI is the floor" },
  ],
  checks: [
    {
      "id": "design.library-instances",
      "rule": "Every node is an instance of a library component.",
      "reads": [
        "component-report"
      ],
      "planted": 3,
      "ok": true,
      "problems": []
    },
    {
      "id": "values.on-token",
      "rule": "Every value comes from a token; with a tier threshold, from that tier.",
      "reads": [
        "token-report"
      ],
      "planted": 4,
      "ok": true,
      "problems": []
    },
    {
      "id": "a11y.contrast-apca",
      "rule": "Text meets APCA Bronze: Lc 75 under 16 px, Lc 60 at 16 px and above.",
      "reads": [
        "contrast-report"
      ],
      "planted": 4,
      "ok": true,
      "problems": []
    },
    {
      "id": "emphasis.drawn-levels",
      "rule": "Each text level is at least the threshold in Lc from the next, and none overlap.",
      "reads": [
        "capture"
      ],
      "planted": 3,
      "ok": true,
      "problems": []
    },
    {
      "id": "ux.state-matrix",
      "rule": "Empty, loading, error and full are all drawn.",
      "reads": [
        "state-captures"
      ],
      "planted": 2,
      "ok": true,
      "problems": []
    },
    {
      "id": "a11y.keyboard-path",
      "rule": "No keyboard violation, and every control reached with the keyboard.",
      "reads": [
        "axe-report"
      ],
      "planted": 3,
      "ok": true,
      "problems": []
    },
    {
      "id": "capture.provenance",
      "rule": "The capture says its app, build, viewport, theme and time.",
      "reads": [
        "capture"
      ],
      "planted": 4,
      "ok": true,
      "problems": []
    },
    {
      "id": "capture.matrix",
      "rule": "Captures cover light and dark at the narrowest and widest supported widths.",
      "reads": [
        "capture"
      ],
      "planted": 2,
      "ok": true,
      "problems": []
    },
    {
      "id": "research.citations-resolve",
      "rule": "Every claim cites a source, and every cited source is in the list with an address.",
      "reads": [
        "finding",
        "sources"
      ],
      "planted": 4,
      "ok": true,
      "problems": []
    },
    {
      "id": "research.dates",
      "rule": "Every source has a date, and every claim about now says as of when.",
      "reads": [
        "finding",
        "sources"
      ],
      "planted": 3,
      "ok": true,
      "problems": []
    },
    {
      "id": "research.confidence-stated",
      "rule": "The finding states its confidence: low, medium or high.",
      "reads": [
        "finding"
      ],
      "planted": 3,
      "ok": true,
      "problems": []
    },
    {
      "id": "research.quote-length",
      "rule": "No quote runs longer than the threshold in words.",
      "reads": [
        "finding"
      ],
      "planted": 2,
      "ok": true,
      "problems": []
    },
    {
      "id": "review.context",
      "rule": "The desired result is inferred from named sources, every expectation cites one and names its layer, every layer is covered or skipped with a reason, every reference was opened, the stage and the audience are named, each IA and content expectation says whom it serves, and each interactive element and trigger is listed by id.",
      "reads": [
        "context"
      ],
      "planted": 10,
      "ok": true,
      "problems": []
    },
    {
      "id": "review.states",
      "rule": "Every interactive element and trigger has each state it implies, captured and viewed or skipped with a reason, and each says how it's reached.",
      "reads": [
        "context",
        "states"
      ],
      "planted": 7,
      "ok": true,
      "problems": []
    },
    {
      "id": "review.resolution",
      "rule": "Each finding's detail spans enough pixels at the density captured and the scale viewed; else it's inconclusive.",
      "reads": [
        "states",
        "findings"
      ],
      "planted": 4,
      "ok": true,
      "problems": []
    },
    {
      "id": "review.findings",
      "rule": "Every finding says whether it's visual, implementation, technical or a solution risk, its layer, and its expected result's source; fidelity cites a reference, and a blocker before release says why it can't wait.",
      "reads": [
        "context",
        "findings"
      ],
      "planted": 6,
      "ok": true,
      "problems": []
    },
    {
      "id": "review.expectations",
      "rule": "Every expectation is answered: met by captured states, an issue with its findings, or inconclusive with a reason; motion cites `vqa motion` evidence.",
      "reads": [
        "context",
        "states",
        "findings"
      ],
      "planted": 5,
      "ok": true,
      "problems": []
    }
  ],
  calibration: [
    {
      tool: "vqa",
      rounds: [{ tool: "vqa", date: "2026-10-28", raised: 9, partly: 11, missed: 8, weakest: "ia-content", leaks: 4, line: "28 notes: 9 raised, 11 partly, 8 missed; weakest layer IA and content; 4 independence leaks" }],
    },
  ],
  tools: [
    {
      tool: "vqa", implements: ["vqa.literal-diff", "vqa.planted-defect"], hash: "05d6115fb823c1d0a6b1e0f3a9d2c4b5e6f708192a3b4c5d6e7f8091a2b3c4d5", trusted: false, trusted_by: null,
      why: "It has no intent lock yet, so there's nothing to hold its changes to. Each new version needs you.",
      manifest: "09-tools/vqa/vqa.tool.json", entry: "09-tools/vqa/vqa.py", files: ["09-tools/vqa/lib/diff.py", "09-tools/vqa/vqa.py", "09-tools/vqa/vqa.tool.json"],
    },
    {
      tool: "research-check", implements: ["research.depth", "research.retro"], hash: "27da09e3278c0a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293", trusted: true, trusted_by: "you",
      why: "You approved this version.",
      manifest: "09-tools/research-check.tool.json", entry: "09-tools/research-check.py", files: ["09-tools/research-check.py", "09-tools/research-check.tool.json"],
    },
  ],
  unreadable: [{ path: "09-tools/vault-health.tool.json", why: "Doesn't match the tool schema: Additional properties are not allowed ('files' was unexpected)" }],
  proposals: [{ id: "002-harness-research-finding-v2", title: "Harness research.finding v2: allow quotes up to 40 words", state: "proposed", created: "2026-10-28T18:57:30-07:00" }],
};

/** The sample's answers to the screen's actions, applied to the sample so the screen shows their result (R4 F5). */
export function sampleHarnessAction(method: string, p: Record<string, unknown>): unknown {
  const h = sampleHarnesses;
  if (method === "harness_decide") {
    const run = h.runs.find((r) => r.run === p.run);
    if (!run) throw new Error(`no run ${String(p.run)}`);
    // As the gate does: a run held because its harness changed takes no decision.
    if (run.blocked?.reason === "harness-changed")
      throw new Error(`${run.run} is held because its harness isn't the reviewed one; a decision can't count until a review approves the change`);
    run.decisions[String(p.criterion)] = { result: String(p.result), by: "owner", at: new Date().toISOString() };
    return { recorded: true };
  }
  const tool = (name: unknown): WorkspaceCheck => {
    const t = h.tools.find((x) => x.tool === name);
    if (!t) throw new Error(`no workspace tool ${String(name)}`);
    return t;
  };
  if (method === "harness_trust_tool") {
    const t = tool(p.tool);
    if (p.revoke) Object.assign(t, { trusted: false, trusted_by: null, why: "You withdrew your approval. Each new version needs you." });
    else Object.assign(t, { trusted: true, trusted_by: "you", why: "You approved this version." });
    return p.revoke ? { trusted: false, revoked: 1 } : { trusted: true, hash: t.hash };
  }
  if (method === "harness_intent") {
    // Checking trusts each merged tool whose lock replays; the sample's merged ones all do.
    const merged = h.tools.filter((t) => !t.trusted && t.why.startsWith("Merged"));
    for (const t of merged) Object.assign(t, { trusted: true, trusted_by: "merge", why: "Trusted by its merge: its self-test replays the cases it was approved with." });
    return merged.map((t) => ({ tool: t.tool, hash: t.hash, status: "holds", notes: [], trusted: false }));
  }
  throw new Error(`no sample for ${method}`);
}
