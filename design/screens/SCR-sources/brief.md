---
# Screen brief (G0), drafted by an agent on 2026-12-10 from the built screen and the journeys (origin: inferred).
id: SCR-sources
nav: NAV-sources
origin: inferred
experience_purpose: evaluation
primary_role: ROLE-practitioner
jobs:
  - JOB-02
tasks:
  - id: TASK-SCR-sources.1
    goal: Connect a skills repo, muted
    step_target: 3
  - id: TASK-SCR-sources.2
    goal: See each source's licence and updates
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
  - NAV-sources
exit:
  - NAV-home
failures:
  - failure: the address isn't a repo
    recovery: say what was wrong with the address and keep it in the box
cost_of_mistake: high
frequency: monthly
device: desktop
success_measure: Every adopted item's licence visible and its adoption revertible (INT-04)
out_of_scope:
  - Running agents (Warpcore, D277)
required_elements:
  - heading: "Sources"
  - region: "Listener inbox"
  - region: "Order of preference"
  - action: "Connect"
    drives: TASK-SCR-sources.1
decisions:
  - decision: A new source arrives muted until items are switched on
    cites: [INS-0004]
  - decision: Licence shows on every source row
    cites: [INS-0001]
---

# SCR-sources

