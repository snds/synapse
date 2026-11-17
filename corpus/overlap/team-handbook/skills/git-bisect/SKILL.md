---
name: git-bisect
description: Find the commit that introduced a regression with git bisect, marking commits good or bad by hand or with a script that runs the test.
triggers: ["git bisect", "which commit broke this", "find the bad commit", "regression hunt"]
---

# Git bisect

Binary search the history for the commit that broke something.

## Start

```bash
git bisect start
git bisect bad              # the current commit is broken
git bisect good v2.3.0      # this tag worked
```

Git checks out a commit halfway between. Test it, then mark it:

```bash
git bisect good   # or: git bisect bad
```

## Automate it

If a command can tell good from bad by its exit code, let git run it:

```bash
git bisect run ./scripts/check.sh
```

Exit 0 means good, 1 to 127 means bad, and 125 means skip this commit.

## Finish

Git prints the first bad commit. Note it, then run `git bisect reset` to go back to where you were.
