---
name: commit-messages
description: Write clear git commit messages in the conventional commits style, with a type, an optional scope and a short summary, plus a body that explains why.
triggers: ["commit message", "write the commit", "conventional commit"]
---

# Commit messages

A good commit message tells a reader why the change was made.

## The format

```
<type>(<scope>): <summary>

<body: why, not how>
```

- **type:** feat, fix, docs, refactor, test, chore.
- **scope:** the part of the code, such as `parser` or `api`. Optional.
- **summary:** imperative mood, under 72 characters, no full stop.

## The body

Explain the reason for the change and anything surprising. Wrap at 72 characters.
Mention a breaking change with `BREAKING CHANGE:` at the start of a line.

## Examples

```
fix(parser): accept a byte-order mark before frontmatter
feat(api): add pagination to the list endpoint
```

## Keep commits small

One logical change per commit makes the message easy to write.
