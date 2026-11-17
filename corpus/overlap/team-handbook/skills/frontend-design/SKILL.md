---
name: frontend-design
description: "Frontend design review for web pages and components: check the interface's quality and accessibility before it ships."
triggers: ["design review", "check this page", "is this accessible", "frontend design review"]
---

# Frontend design review

Go through a built page before it ships and list what fails.

## Keyboard

- Every control can be reached with Tab, in a sensible order.
- Focus is always visible.
- Nothing traps the keyboard.

## Screen readers

- Every image has alt text, or an empty alt when it is decoration.
- Form fields have labels that are read aloud.
- Headings go in order, with one top-level heading.

## Contrast and size

- Body text meets 4.5:1 against its background.
- Touch targets are at least 24 by 24 pixels.

## Report

List each failure with the element, the rule it breaks and a suggested fix, worst first.
