---
# Screen brief (G0), drafted by an agent on 2026-12-10 from the built screen and the journeys (origin: inferred).
id: SCR-overview
nav: NAV-home
origin: inferred
experience_purpose: operational
primary_role: ROLE-newcomer
jobs:
  - JOB-04
tasks:
  - id: TASK-SCR-overview.1
    goal: See what needs you
    step_target: 2
  - id: TASK-SCR-overview.2
    goal: Open the failing checks
    step_target: 2
  - id: TASK-SCR-overview.3
    goal: Open a project
    step_target: 2
  - id: TASK-SCR-overview.4
    goal: Answer what an agent asks
    step_target: 3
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
  - NAV-home
exit:
  - NAV-home
failures:
  - failure: the workspace can't be read
    recovery: say so and offer to try again
cost_of_mistake: low
frequency: daily
device: desktop
success_measure: A newcomer says what needs them within 5 seconds, 4 of 5 (ASM-0002)
out_of_scope:
  - Running agents (Warpcore, D277)
required_elements:
  - heading: "Overview"
  - region: "Needs you"
  - region: "Agents ask"
  - region: "Upkeep"
  - region: "Workspace"
  - region: "Projects"
  - link: "Checks"
    drives: TASK-SCR-overview.2
decisions:
  - decision: What needs you sits first, above what agents ask, upkeep and projects
    cites: [INS-0002]
  - decision: Needs you holds only the app's own items and what runs out; what agents ask has one row and a page of its own (Sean, 2027-01-01)
    cites: [INS-0002]
  - decision: Each count says whether it is a warning
    cites: [INS-0001, ASM-0002]
---

# SCR-overview

