---
name: check-before-done
description: Never claim work is finished, fixed or passing without running the command that proves it and reading its output. Evidence before claims.
triggers: ["is it done", "before I say it's fixed", "verify", "ready to commit"]
---

# Check before done

Claiming something works without checking is not honest. Run the proof first.

## The gate

Before any claim of success:
1. **Identify** the command that proves the claim.
2. **Run** it, fresh and in full.
3. **Read** the whole output and the exit code.
4. **Only then** state the result, with the evidence.

## Common claims and their proof

| Claim | Proof |
|---|---|
| Tests pass | the test command's output shows zero failures |
| The build works | the build command exits 0 |
| The bug is fixed | the original reproduction no longer fails |
| The linter is clean | the linter's output, not a guess |

## Red flags

- Words like "should", "probably" or "seems to".
- Trusting another agent's report without checking it.
- Feeling done and wanting to move on.

Evidence first, every time.
