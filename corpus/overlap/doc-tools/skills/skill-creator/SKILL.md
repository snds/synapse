---
name: skill-creator
description: Guide for creating effective skills. Use when users want to create a new skill, or update an existing skill, that extends an agent's capabilities with specialised knowledge, workflows, or tool integrations.
license: Complete terms in LICENSE.txt
---

# Skill Creator

## About skills

Skills are folders of instructions, scripts and resources that an agent loads when they are
relevant. Each has a SKILL.md with `name` and `description` frontmatter.

## Anatomy of a skill

```
skill-name/
  SKILL.md
  scripts/      executable code for deterministic steps
  references/   documentation loaded into context only when needed
  assets/       files used in the output, such as templates
```

## Progressive disclosure

The name and description are always in context. The SKILL.md body loads when the skill triggers.
References load only when the agent needs them. Keep the SKILL.md body short.

## Writing the description

The description is the primary triggering mechanism. Include what the skill does and the specific
contexts for when to use it.

## Process

1. Understand the skill with concrete examples of how it will be used.
2. Plan the reusable scripts, references and assets.
3. Write the SKILL.md.
4. Test it on real tasks and iterate.
