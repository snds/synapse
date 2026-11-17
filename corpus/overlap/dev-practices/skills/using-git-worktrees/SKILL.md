---
name: using-git-worktrees
description: Use when starting feature work that needs isolation from the current workspace. Creates an isolated git worktree with smart directory selection and safety checks, then runs project setup and a baseline test.
---

# Using Git Worktrees

## Overview

Git worktrees create isolated workspaces that share the same repository, so you can work on
several branches at once without switching.

## Directory selection

1. Check for an existing `.worktrees/` or `worktrees/` directory and use it.
2. Check the project's instruction file for a preference.
3. Otherwise ask the person where worktrees should live.

## Safety check

For a project-local directory, verify it is ignored with `git check-ignore`. If not, add it to
`.gitignore` and commit, so worktree contents never get tracked.

## Creation

```bash
git worktree add "$path" -b "$BRANCH_NAME"
cd "$path"
```

## Setup and baseline

Auto-detect the project type and install dependencies. Run the tests to get a clean baseline.
If tests fail, report it and ask whether to proceed.

## Report

Say where the worktree is and that the baseline tests pass.
