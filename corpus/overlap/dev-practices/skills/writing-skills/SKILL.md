---
name: writing-skills
description: Use when creating new skills, editing existing skills, or checking that skills work before deployment. Write the SKILL.md, test it against realistic pressure scenarios, and close the loopholes agents find.
---

# Writing Skills

## Overview

Writing a skill is test-driven development applied to process documentation. Watch an agent fail
without the skill, write the skill, then watch it succeed.

## SKILL.md structure

Frontmatter with `name` and `description`. The description says when to use the skill, in the
words of the situation, starting "Use when".

Then: an overview, when to use it, the core pattern, a quick reference, and common mistakes.

## Description is for discovery

The agent reads only the description when choosing skills. Include the symptoms and the words a
person would use. Don't summarise the workflow there.

## Keep it small

Move heavy reference into separate files. Put reusable tools in scripts.

## Testing skills

Run realistic scenarios without the skill and record what the agent does wrong. Add the skill and
run them again. Each new rationalisation the agent finds gets an explicit counter in the skill.
