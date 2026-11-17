---
name: pdf
description: Comprehensive PDF manipulation toolkit for extracting text and tables, creating new PDFs, merging and splitting documents, and handling forms. Use when the task involves reading, filling in, or generating PDF files.
license: Proprietary. LICENSE.txt has complete terms
---

# PDF Processing Guide

## Overview

This guide covers PDF processing with Python libraries and command-line tools.

## Python libraries

### pypdf: basic operations
Merge PDFs:
```python
from pypdf import PdfWriter, PdfReader
writer = PdfWriter()
for pdf_file in ["doc1.pdf", "doc2.pdf"]:
    reader = PdfReader(pdf_file)
    for page in reader.pages:
        writer.add_page(page)
```
Split a PDF by writing each page to its own file. Rotate pages with `page.rotate(90)`.

### pdfplumber: text and table extraction
```python
import pdfplumber
with pdfplumber.open("document.pdf") as pdf:
    for page in pdf.pages:
        text = page.extract_text()
        tables = page.extract_tables()
```

### reportlab: create PDFs
Draw text, lines and tables onto a canvas to generate new documents.

## Forms

To fill in a PDF form, list its fields first, then write values for each field by name.

## OCR for scanned documents

Convert pages to images with pdf2image and extract text with pytesseract.

## Command-line tools

`qpdf` merges, splits and decrypts. `pdftotext` extracts text keeping the layout.
