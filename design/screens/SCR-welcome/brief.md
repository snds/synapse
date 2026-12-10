---
# Screen brief (G0), drafted by an agent on 2026-12-10 from the built screen and the journeys (origin: inferred).
id: SCR-welcome
nav: NAV-welcome
origin: inferred
experience_purpose: onboarding
primary_role: ROLE-newcomer
jobs:
  - JOB-01
tasks:
  - id: TASK-SCR-welcome.1
    goal: Connect the agent apps found
    step_target: 2
  - id: TASK-SCR-welcome.2
    goal: Start a new workspace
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
  - NAV-welcome
exit:
  - NAV-home
failures:
  - failure: no agent apps on this computer
    recovery: say so and offer the blank workspace
cost_of_mistake: high
frequency: once
device: desktop
success_measure: At least one app wired in J1, in 15 minutes or less
out_of_scope:
  - Running agents (Warpcore, D277)
required_elements:
  - heading: "Connect your agents."
  - group: "Agent apps found"
  - region: "What connecting changes"
decisions:
  - decision: Each app found gets a switch, on by default
    cites: [ASM-0002]
  - decision: What connecting changes is said before anything changes
    cites: [INS-0001]
---

# SCR-welcome

