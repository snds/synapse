---
name: spec-completeness
description: "Checks that a spec or product requirements document is complete before it's shared: a problem, goals, non-goals, success measures, requirements and open questions. Use when reviewing or finishing a spec."
metadata:
  tier: cross-cutting
  triggers: "is the spec complete, review this spec, check the requirements, spec review, finish the spec"
---

# Is the spec complete?

A spec is complete when someone who wasn't in the room could build the right thing from it.
Check each line. A missing line is named in the review, not skipped.

- [ ] **Problem:** who has it, how we know, and why it matters now.
- [ ] **Goals:** what will be true when this ships, each one specific.
- [ ] **Non-goals:** what this deliberately won't do, so nobody builds it by accident.
- [ ] **Success measures:** each goal has a measure, with today's number and the target, and when it will be read.
- [ ] **Requirements:** what it must do, each one testable. Must-haves are separate from nice-to-haves.
- [ ] **Users and cases:** the main paths, plus what happens when things go wrong or are empty.
- [ ] **Open questions:** each with an owner and a date to answer it by.
- [ ] **Owner and status:** who decides, and whether this is a draft, in review or agreed.

## The report

List what passed, what's missing and what's vague. A vague goal ("improve onboarding") counts as missing until it's measurable.
