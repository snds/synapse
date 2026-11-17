---
name: test-first
description: Write a failing test before any production code, watch it fail, then write the smallest code that makes it pass. Use for every feature and bug fix.
triggers: ["write the test first", "red green refactor", "tdd", "add a failing test"]
---

# Test first

Every change starts with a test that fails for the right reason.

## The loop

1. **Red.** Write one small test for the next piece of behaviour. Run it and watch it fail.
2. **Green.** Write the least production code that makes the test pass. Nothing extra.
3. **Refactor.** Clean up names and duplication while every test stays green.

Repeat the loop for each behaviour. Keep each loop to a few minutes.

## Why watch it fail

A test you never saw fail might not test anything. If the test passes straight away, it checks
behaviour that already exists, or it checks nothing. Fix the test before you write code.

## Rules of thumb

- One behaviour per test. Name the test after the behaviour.
- Never write production code without a failing test that asks for it.
- If you wrote code before the test, delete the code and start again from the test.
- Bug fixes start with a test that reproduces the bug.

## When it feels slow

Smaller steps feel slower and finish sooner. Mocks are a smell when they stand in for your own code.
