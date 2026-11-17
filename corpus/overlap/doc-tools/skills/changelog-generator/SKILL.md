---
name: changelog-generator
description: Automatically creates user-facing changelogs from git commits by analysing commit history, categorising changes, and transforming technical commits into clear, customer-friendly release notes.
license: Complete terms in LICENSE.txt
---

# Changelog Generator

## When to use

Preparing release notes for a new version, or a weekly summary of what shipped.

## What it does

1. Scans the git history between two tags or dates.
2. Categorises the changes: new features, improvements, bug fixes, breaking changes.
3. Translates technical commit messages into language users understand.
4. Filters out noise such as refactors, test changes and internal tooling.
5. Writes the entries under a version heading with the release date.

## Usage

```bash
git log v1.3.0..HEAD --oneline
```
Then ask for a changelog for that range.

## Tips

- Keep an Unreleased section at the top of CHANGELOG.md.
- Link each entry to its pull request.
- Newest version first.
