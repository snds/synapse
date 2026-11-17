---
name: pptx
description: Presentation creation, editing, and analysis. Use when working with PowerPoint files (.pptx) to create new slide decks, modify slides and layouts, add speaker notes, or extract the text of a deck.
license: Proprietary. LICENSE.txt has complete terms
---

# PPTX creation, editing, and analysis

## Reading a deck

Extract the text of every slide with markitdown:
```bash
python -m markitdown deck.pptx
```

## Creating a new deck

Build slides from HTML layouts with a converter, or with python-pptx directly. Choose a palette
and fonts first, and keep them consistent across slides.

## Editing an existing deck

Unpack the archive and edit the slide XML files, or use python-pptx to change text frames,
replace images and reorder slides.

## Speaker notes

Each slide has a notes page; add or edit its text frame.

## Check visually

Render the slides to images with LibreOffice and look at each one for overflowing text and
overlapping shapes.
