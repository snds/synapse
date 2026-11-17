# Where learnings go

A **learning** is anything worth keeping: a fact, a lesson from a mistake, a method that worked, a useful link.
Every learning moves through three stops.

```text
inbox  ->  notes  ->  archive
```

1. **Inbox** (`06-context/inbox/`): drop it here as soon as it comes up, rough is fine. One note per learning.
2. **Notes** (`08-knowledge/`): at least once a week, sort the inbox. Each item becomes a proper note, joins one that exists, or is thrown away. A proper note has the frontmatter below and says what it means in its first line.
3. **Archive** (`_archive/`): when a note stops being true or useful, move it here with a line saying when and why. Don't delete it.

## The frontmatter every note carries

```yaml
---
title: "What this note is about, in a few words"
created: YYYY-MM-DD
updated: YYYY-MM-DD
source: "where it came from: a link, a book, a conversation, or 'own experience'"
status: inbox | note | archived
tags: [topic, another-topic]
---
```

- **title, created and status** are required. The rest are filled in when known.
- **source** is required before a note leaves the inbox.
- Use `YYYY-MM-DD` dates.

## Rules for agents

- When you learn something lasting in a session, add it to the inbox. Don't put it straight into notes.
- When sorting, merge into an existing note before making a new one. One topic, one note.
