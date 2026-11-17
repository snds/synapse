---
name: docx
description: Comprehensive document creation, editing, and analysis with support for tracked changes, comments, formatting preservation, and text extraction. Use when working with Word documents (.docx).
license: Proprietary. LICENSE.txt has complete terms
---

# DOCX creation, editing, and analysis

## Overview

A .docx file is a ZIP archive of XML files. Choose the workflow by the task.

## Reading content

Convert the document to markdown with pandoc, keeping tracked changes:
```bash
pandoc --track-changes=all path-to-file.docx -o output.md
```

## Creating a new document

Use the docx JavaScript library. Use built-in heading styles, real lists and tables, and add
images, headers and footers through the library.

## Editing an existing document

Unpack the archive and edit `word/document.xml` directly.

### Redlining workflow for review
When a reviewer must see the changes, use tracked changes: mark deleted text with `<w:del>` and
inserted text with `<w:ins>`. Change only the runs that need it and preserve the formatting of the
others.

### Comments
Add a comment in the comments part and anchor it in the document by its id.

## Verify

Repack the document, convert it to markdown again, and check every change is present.
