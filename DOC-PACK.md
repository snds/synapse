---
doc_pack: "1.0"
kind: app
flags: [accounts, ai, data-store, desktop, mobile, ui]
adopted: 2026-11-21
phase_pattern: "^(L\d+d?)\s*·\s*(.*)$"
roles:
  trd: docs/plan/02-architecture.md, docs/plan/06-security.md, docs/plan/14-open-decisions.md, docs/plan/18-workspace-layers.md
  app_flow: docs/plan/03-app-experience.md, docs/plan/18b-journeys.md
  plan: docs/stage-l/STAGE-L.md
  testing: docs/plan/05-measurement.md
  decisions: docs/plan/decisions.md
  threats: docs/stage-l/security-review.md
  readiness: n/a (not required for app)
---

# Doc pack

Adopted mid-flight. The roles above point at docs this project already had; nothing was
rewritten. `DOC-PACK.baseline.json` holds the gaps found on the adoption date. Run
`gate --ratchet`: old gaps report as DEBT, new gaps fail, so new phases meet the full
standard. Pay debt down, then `gate --update-baseline` (it only ever removes entries).
Standard: `02-shared-references/doc-pack-standard.md` in the workspace.
