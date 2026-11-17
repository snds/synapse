---
name: design-tokens
description: "Names design tokens in a steady pattern and checks a component before it ships, with accessibility checked before done. Use when naming a token, adding a component, or reviewing one."
metadata:
  tier: cross-cutting
  triggers: "name a design token, token naming, component checklist, review a component, design tokens"
---

# Design tokens and the component checklist

## Naming a token

A **token** is a named design value, such as a colour, a space or a font size. Code and designs use the name, never the raw value.

Name tokens in three parts, from general to specific:

```text
<category>-<role>-<variant>
color-text-muted
color-surface-raised
space-inset-small
font-size-body
```

- **Category:** what kind of value it is (color, space, size, font, radius, shadow, motion).
- **Role:** what it's for, not what it looks like. `color-text-danger`, never `color-red`.
- **Variant:** only when there's more than one (`small`, `large`, `hover`, `disabled`).
- Use lowercase and hyphens. Keep the same order everywhere.
- Raw values (a palette such as `blue-500`) can exist, but components use the role tokens that point at them.

## The component checklist

Before a component is done, check each line:

- [ ] It uses tokens only: no raw colours, sizes or spacing.
- [ ] Every state is designed: default, hover, focus, pressed, disabled, loading, error, empty.
- [ ] It works with long text, short text and no text.
- [ ] It works at the smallest and largest screen sizes it supports.
- [ ] Its name and its parts are written down where others will find them.

## Accessibility, before done

- [ ] Text contrast is at least 4.5:1 (3:1 for large text and for icons that carry meaning).
- [ ] It can be reached and used with the keyboard alone, and the focus is visible.
- [ ] It has a name a screen reader can say, and its state is announced.
- [ ] Nothing relies on colour alone to carry meaning.
- [ ] Motion can be reduced, and nothing flashes more than three times a second.

A component that fails a line isn't done. Fix it, or list the gap when you hand it over.
