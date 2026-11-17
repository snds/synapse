---
name: word-documents
description: Create and edit Word documents (.docx), including tracked changes, comments, headings, tables and images. Read existing documents as text first.
triggers: ["word document", "docx", "tracked changes", "edit the contract"]
---

# Word documents

Make and change `.docx` files.

## Read a document

Convert it to text first with pandoc to see what is there:

```bash
pandoc --track-changes=all contract.docx -o contract.md
```

## Make a new document

Use the `docx` library in JavaScript, or python-docx. Use real heading styles so the table of
contents works. Add tables, images, headers and footers through the library, not raw XML.

## Edit an existing document

- Unpack the `.docx` (it is a zip) and edit `word/document.xml` for precise changes.
- For a reviewer, make **tracked changes**: wrap removed text in `<w:del>` and new text in `<w:ins>`.
- Add comments with the comments part, linked by id.
- Change only the runs you need; keep the formatting of the rest.

## Check the result

Pack the document again, then convert it to text and read it back to confirm each change landed.
