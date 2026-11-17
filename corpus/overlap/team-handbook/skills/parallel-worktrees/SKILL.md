---
name: parallel-worktrees
description: Start feature work in an isolated git worktree so several branches can be worked on at once without switching. Pick the worktree folder, check it is ignored, install and run the tests.
triggers: ["new worktree", "isolated workspace", "work on two branches", "git worktree"]
---

# Parallel worktrees

Use a git worktree to keep each feature in its own folder.

## Pick the folder

1. If `.worktrees/` or `worktrees/` already exists in the project, use it.
2. Otherwise check the project's instructions for a preferred place.
3. Otherwise ask the person.

## Make sure the folder is ignored

A worktree folder inside the project must be in `.gitignore`. Check with `git check-ignore`.
If it isn't ignored, add it and commit that first, so the worktree's files never get committed.

## Create it

```bash
git worktree add .worktrees/<branch> -b <branch>
cd .worktrees/<branch>
```

## Set it up

- Install dependencies with the project's own tool (npm, cargo, pip and so on).
- Run the test suite. It must pass before you start, so later failures are yours.

## Clean up

When the branch is merged, remove the worktree with `git worktree remove`.
