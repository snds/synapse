---
# Screen brief (G0), drafted by an agent on 2026-12-10 from the built screen and the journeys (origin: inferred).
id: SCR-skills
nav: NAV-skills
origin: inferred
experience_purpose: reading
primary_role: ROLE-practitioner
jobs:
  - JOB-02
tasks:
  - id: TASK-SCR-skills.1
    goal: Find a skill and read what it does
    step_target: 2
  - id: TASK-SCR-skills.2
    goal: Make a new skill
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
  - NAV-skills
exit:
  - NAV-home
failures:
  - failure: the skill file can't be read
    recovery: show the skill's name with a note that it couldn't be read
cost_of_mistake: low
frequency: weekly
device: desktop
success_measure: A practitioner finds a named skill in under 10 seconds
out_of_scope:
  - Running agents (Warpcore, D277)
required_elements:
  - heading: "Skills"
  - action: "New skill"
    drives: TASK-SCR-skills.2
  - field: "Name"
decisions:
  - decision: Hub, spoke and tier stay as filters, not headings
    cites: [INS-0003]
  - decision: Each skill shows its one-line summary first
    cites: [INS-0001]
---

# SCR-skills

