---
name: changelog-update
description: Update CHANGELOG.md for a release by turning the commits since the last tag into user-facing entries grouped as Added, Changed, Fixed and Removed.
triggers: ["update the changelog", "changelog", "what changed since the last release", "release notes"]
---

# Changelog update

Keep a changelog that people, not machines, can read.

## Gather the changes

```bash
git log $(git describe --tags --abbrev=0)..HEAD --oneline
```

## Write entries for users

- Group entries under **Added**, **Changed**, **Fixed** and **Removed**.
- Write each entry as what a user notices, not what the code does.
- Leave out internal changes such as refactors and test-only commits.
- Link each entry to its pull request.

## The release heading

Add a heading with the version and the date, newest at the top:

```
## [1.4.0] - 2026-03-02
```

Keep an **Unreleased** section at the top for changes that haven't shipped.
