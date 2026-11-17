---
name: xlsx
description: Comprehensive spreadsheet creation, editing, and analysis with support for formulas, formatting, data analysis, and visualization. Use when working with Excel files (.xlsx, .xlsm) or tabular data that needs formulas.
license: Proprietary. LICENSE.txt has complete terms
---

# XLSX creation, editing, and analysis

## Requirements for outputs

- Zero formula errors: no `#REF!`, `#DIV/0!`, `#VALUE!` or `#NAME?` in the delivered file.
- Use formulas instead of hard-coded calculated values, so the spreadsheet stays dynamic.

## Colour coding for financial models

Blue text for hard-coded inputs, black text for formulas, green for links to other sheets.

## Reading and analysing data

```python
import pandas as pd
df = pd.read_excel("file.xlsx")
all_sheets = pd.read_excel("file.xlsx", sheet_name=None)
```

## Creating and editing with formulas

```python
from openpyxl import load_workbook
wb = load_workbook("existing.xlsx")
sheet = wb.active
sheet["D10"] = "=SUM(D2:D9)"
wb.save("modified.xlsx")
```

## Recalculating formulas

openpyxl writes formulas but does not calculate them. Run the recalculation script, which uses
LibreOffice, and check its report for any errors before delivering.

## Formatting

Number formats for currency, percentages and dates. Freeze panes on the header row.
