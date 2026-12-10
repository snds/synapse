---
# Screen brief (G0), drafted by an agent on 2026-12-10 from the built screen and the journeys (origin: inferred).
id: SCR-checks
nav: NAV-checks
origin: inferred
experience_purpose: operational
primary_role: ROLE-practitioner
jobs:
  - JOB-04
  - JOB-06
tasks:
  - id: TASK-SCR-checks.1
    goal: See which checks fail and why
    step_target: 1
  - id: TASK-SCR-checks.2
    goal: Review a fix and apply it
    step_target: 3
  - id: TASK-SCR-checks.3
    goal: See the trend this week
    step_target: 1
data:
  - object: OBJ-workspace
    volume: typical 1, max 5
states:
  loading: Reading the workspace
  empty: Nothing here yet, with the next step
  error: Couldn't read the workspace. Try again.
  partial: Some items couldn't be read; the rest are shown
  no_permission: The folder can't be written; Synapse only reads it
entry:
  - NAV-checks
exit:
  - NAV-home
failures:
  - failure: a fix can't be applied
    recovery: keep the finding open and say why the fix failed
cost_of_mistake: medium
frequency: weekly
device: desktop
success_measure: Findings trend down over the two-week trial (X19)
out_of_scope:
  - Running agents (Warpcore, D277)
required_elements:
  - heading: "Checks"
  - tab: "Fixes"
    drives: TASK-SCR-checks.2
  - action: "Fix"
    drives: TASK-SCR-checks.2
  - region: "Trend · this week"
decisions:
  - decision: Failing checks first, each with its fix beside it
    cites: [INS-0002]
  - decision: Raw verdicts and ids behind a Show toggle
    cites: [INS-0003]
---

# SCR-checks

