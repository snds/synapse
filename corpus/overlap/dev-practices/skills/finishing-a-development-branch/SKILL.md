---
name: finishing-a-development-branch
description: Use when implementation is complete and all tests pass, and you need to decide how to integrate the work. Verifies the tests, then offers to merge locally, open a pull request, keep the branch, or discard it.
---

# Finishing a Development Branch

## Overview

Guide the completion of development work with clear options.

## Step 1: Verify tests

Run the project's test suite. If tests fail, stop: the branch is not ready.

## Step 2: Find the base branch

Work out which branch this one split from, usually main.

## Step 3: Present the options

1. Merge back to the base branch locally.
2. Push and create a pull request.
3. Keep the branch as it is.
4. Discard this work.

## Step 4: Execute the choice

Merge, or push and open the pull request, or leave it, or delete the branch after typed
confirmation.

## Step 5: Clean up the worktree

Remove the worktree for options 1 and 4.
