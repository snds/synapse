---
name: test-driven-development
description: Use when implementing any feature or bugfix, before writing implementation code. Write the test first, watch it fail, write minimal code to pass, then refactor.
---

# Test-Driven Development

## Overview

Write the test first. Watch it fail. Write minimal code to pass. Refactor.
If you didn't watch the test fail, you don't know it tests the right thing.

## Red-Green-Refactor

### RED: write a failing test
Write one minimal test showing what should happen. One behaviour, a clear name, real code rather
than mocks wherever you can.

### Verify RED
Run the test. Confirm it fails, and fails because the feature is missing, not because of a typo.

### GREEN: minimal code
Write the simplest production code that passes the test. Don't add features the test doesn't need.

### Verify GREEN
Run the tests. The new test passes and every other test still passes.

### REFACTOR
Remove duplication and improve names. Keep the tests green.

## The iron law

No production code without a failing test first. Wrote code before the test? Delete it and start
over from the test.

## Bug fixes

Reproduce the bug with a failing test first, then fix it.
