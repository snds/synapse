---
name: systematic-debugging
description: Use when encountering any bug, test failure or unexpected behaviour, before proposing fixes. Find the root cause first through reproduction, tracing and testing one hypothesis at a time.
---

# Systematic Debugging

## Overview

Random fixes waste time and create new bugs. Always find the root cause before attempting a fix.

## Phase 1: Root cause investigation

- Read error messages and stack traces carefully, all the way through.
- Reproduce the bug consistently. Write down the exact steps.
- Check recent changes: the git diff, new dependencies, configuration.
- Trace the bad value backwards through the call stack to where it starts.

## Phase 2: Pattern analysis

Find similar code that works. Compare it with the broken code and list every difference.

## Phase 3: Hypothesis and testing

- Form a single hypothesis and write it down.
- Test it with the smallest possible change.
- One variable at a time. If the hypothesis is wrong, form a new one; don't pile fixes on top.

## Phase 4: Implementation

Create a failing test that reproduces the bug. Fix the root cause, not the symptom. Verify the
whole suite passes.

## When three fixes fail

Stop and question the architecture instead of trying a fourth fix.
