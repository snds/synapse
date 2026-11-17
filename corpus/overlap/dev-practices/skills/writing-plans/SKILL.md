---
name: writing-plans
description: Use when you have a spec or requirements for a multi-step task, before touching code. Writes a comprehensive implementation plan of bite-sized tasks with exact file paths, complete code and test commands.
---

# Writing Plans

## Overview

Write comprehensive implementation plans assuming the engineer has zero context for our codebase.
Document everything they need: which files to touch, the code, the tests, how to verify.

## Bite-sized task granularity

Each step is one action, two to five minutes:
- write the failing test;
- run it to make sure it fails;
- implement the minimal code to make the test pass;
- run the tests and make sure they pass;
- commit.

## Plan document header

Every plan starts with the goal in one sentence, the architecture in two or three sentences, and
the tech stack.

## Task structure

For each task: the exact files to create or modify, the complete code, the exact command to run
and its expected output.

## Remember

Exact file paths always. Complete code, not "add validation". DRY, YAGNI, TDD, frequent commits.
Save plans to `docs/plans/YYYY-MM-DD-<feature-name>.md`.
