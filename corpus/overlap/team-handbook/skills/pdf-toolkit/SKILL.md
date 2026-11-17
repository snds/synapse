---
name: pdf-toolkit
description: Read, create and change PDF files. Extract text and tables, merge and split documents, fill in forms, and add pages, using Python libraries such as pypdf and pdfplumber.
triggers: ["pdf", "extract text from pdf", "merge pdfs", "fill a pdf form"]
---

# PDF toolkit

Everything you need to work with PDF files from Python.

## Extract text and tables

```python
import pdfplumber
with pdfplumber.open("report.pdf") as pdf:
    for page in pdf.pages:
        print(page.extract_text())
        tables = page.extract_tables()
```

## Merge and split

```python
from pypdf import PdfReader, PdfWriter
writer = PdfWriter()
for name in ["a.pdf", "b.pdf"]:
    for page in PdfReader(name).pages:
        writer.add_page(page)
writer.write("merged.pdf")
```

## Fill in forms

Read the form's fields with `reader.get_fields()`, then set values with
`writer.update_page_form_field_values`. Check every field name first.

## Create a new PDF

Use reportlab to draw text and tables onto pages.

## Scanned PDFs

A scanned PDF has no text layer. Convert pages to images and run OCR with pytesseract.
