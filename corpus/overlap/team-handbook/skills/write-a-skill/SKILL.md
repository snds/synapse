---
name: write-a-skill
description: Create a new agent skill or improve an existing one. Write the SKILL.md with a clear name and a description that says when to use it, keep the body short, and test it on real tasks.
triggers: ["write a skill", "new skill", "improve this skill", "SKILL.md"]
---

# Write a skill

A skill teaches an agent one job it does again and again.

## The folder

```
my-skill/
  SKILL.md        the instructions, with name and description in frontmatter
  scripts/        optional helper scripts
  references/     optional longer docs, read only when needed
```

## The description matters most

The agent decides whether to load the skill from its description alone. Say what the skill does
and when to use it, with the words a person would actually type.

## Keep the body lean

- Put the steps in order.
- Move long reference material into `references/` and link to it.
- Prefer a script over a page of instructions for anything mechanical.

## Test it

1. Write three or four realistic requests that should load the skill.
2. Run them with and without the skill and compare the results.
3. Tighten the description if it loads when it shouldn't, or misses when it should.
