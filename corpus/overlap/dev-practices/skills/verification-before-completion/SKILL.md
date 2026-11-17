---
name: verification-before-completion
description: Use when about to claim that work is complete, fixed or passing, before committing or creating pull requests. Requires running verification commands and confirming their output before making any success claims.
---

# Verification Before Completion

## Overview

Claiming work is complete without verification is dishonesty, not efficiency.
Evidence before claims, always.

## The gate function

Before claiming any status:
1. IDENTIFY: what command proves this claim?
2. RUN: execute the full command, fresh.
3. READ: the full output; check the exit code and count failures.
4. VERIFY: does the output confirm the claim?
5. ONLY THEN: make the claim, with the evidence.

## What counts as proof

- Tests pass: the test output shows 0 failures.
- Build succeeds: the build command exits 0.
- Bug fixed: the original symptom no longer reproduces.
- Agent completed: check the diff yourself; don't trust the report.

## Red flags

Using "should", "probably", "seems to". Expressing satisfaction before verification. About to
commit without running the tests.
