---
name: naming-things
description: Choose good names for variables, functions, modules and products. Names say what a thing is or does, match the domain's words, and avoid vague words like data, manager or util.
triggers: ["what should I call this", "name this function", "better variable name", "rename"]
---

# Naming things

A good name saves a comment.

## For code

- Say what it is or does: `unpaid_invoices`, not `list2`.
- Use the domain's own words, the ones the users say.
- Functions are verbs, values are nouns, booleans read as questions: `is_ready`.
- Avoid vague words: data, info, manager, helper, util, handle.
- Length follows scope: a loop index can be short, a module name can't.

## For products and features

- Say it aloud. Check it isn't already taken in your field.
- Offer three options with a line each on what they suggest.

## Renaming

Rename everywhere at once with the editor's rename tool, and keep the old name as an alias
when other code depends on it.
