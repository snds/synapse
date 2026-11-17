---
name: root-cause-debugging
description: Find the root cause of a bug before changing any code. Reproduce it, trace the bad value back to where it starts, form one hypothesis at a time and test it.
triggers: ["debug this", "find the root cause", "why is this failing", "flaky test"]
---

# Root-cause debugging

Don't guess at fixes. Find out why the bug happens first.

## Phase 1: reproduce

- Get a reliable way to make the bug happen. Write down the exact steps.
- Read the full error message and the stack trace. They often name the cause.
- Check what changed recently: commits, dependencies, configuration.

## Phase 2: trace back

Follow the bad value backwards through the call stack until you find where it first goes wrong.
The place the error shows up is rarely the place the bug lives.

## Phase 3: one hypothesis at a time

- State one hypothesis: "X is null because Y never runs".
- Make the smallest change or add one log line to test it.
- If it is wrong, undo the change and form a new hypothesis. Don't stack fixes.

## Phase 4: fix and prove

Write a failing test that reproduces the bug, then fix the root cause, then run the whole suite.

## Stop signs

If three fixes in a row have failed, stop. The problem is probably the design, not the line.
