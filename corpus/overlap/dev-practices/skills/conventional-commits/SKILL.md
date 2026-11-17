---
name: conventional-commits
description: Use when writing a git commit message. Follow the Conventional Commits format with a type, an optional scope, a short imperative summary, and a body that explains the reason for the change.
---

# Conventional Commits

## Format

```
type(scope): summary

body

footer
```

## Types

feat for a new feature, fix for a bug fix, docs, refactor, test, chore, perf.

## Summary line

Imperative mood ("add", not "added"). Keep it under 72 characters. No trailing period.

## Body

Explain why the change was made, not how. Wrap lines at 72 characters.

## Footer

`BREAKING CHANGE:` followed by what breaks and how to migrate. Reference issues as `Refs #123`.

## Examples

```
feat(auth): add refresh token rotation
fix(cli): exit with code 2 on unknown flags
```

One logical change per commit.
