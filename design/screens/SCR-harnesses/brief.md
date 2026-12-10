---
# Screen brief (G0), drafted by an agent on 2026-12-10 from the built screen and the journeys (origin: inferred).
id: SCR-harnesses
nav: NAV-harnesses
origin: inferred
experience_purpose: evaluation
primary_role: ROLE-practitioner
jobs:
  - JOB-03
tasks:
  - id: TASK-SCR-harnesses.1
    goal: Pick a harness and see its gates
    step_target: 2
  - id: TASK-SCR-harnesses.2
    goal: See its last run and where it stopped
    step_target: 2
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
  - NAV-harnesses
exit:
  - NAV-home
failures:
  - failure: the harness can't be compiled
    recovery: show the draft with the gap named
cost_of_mistake: medium
frequency: monthly
device: desktop
success_measure: A planted bad spec stops at the right gate (J4 step 4)
out_of_scope:
  - Running agents (Warpcore, D277)
required_elements:
  - heading: "Harnesses"
  - region: "Gates"
  - region: "What it's for"
decisions:
  - decision: Gates drawn as pause points in the diagram
    cites: [INS-0004]
  - decision: A harness proposed by an agent waits in its own list
    cites: [INS-0002]
---

# SCR-harnesses

