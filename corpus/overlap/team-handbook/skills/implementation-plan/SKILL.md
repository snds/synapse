---
name: implementation-plan
description: Write a detailed implementation plan from an agreed design, broken into small tasks with exact files, code, tests and commands, so an engineer with no context can follow it.
triggers: ["write a plan", "implementation plan", "break this into tasks", "plan the work"]
---

# Implementation plan

Turn an agreed design into a plan someone with no context can follow step by step.

## Who the plan is for

Assume the reader is a skilled engineer who knows nothing about this codebase and has poor taste in
tests. Spell out every file, every command and every expected result.

## Task size

Each task takes two to five minutes:
- write the failing test;
- run it and see it fail;
- write the code;
- run the test and see it pass;
- commit.

## Each task names

- **Files:** the exact paths to create or change.
- **Code:** the full code, not "add validation here".
- **Commands:** the exact test command and the output to expect.

## The plan's header

Start with the goal in one sentence, the architecture in two or three, and the tech stack.
Save the plan to `docs/plans/` with the date in its name.

## Principles

DRY, YAGNI, test first, frequent commits.
