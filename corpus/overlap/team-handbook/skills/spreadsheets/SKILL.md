---
name: spreadsheets
description: Create, edit and analyse Excel spreadsheets (.xlsx). Keep formulas live instead of hard-coded numbers, format cells, and recalculate before handing the file over.
triggers: ["excel", "xlsx", "spreadsheet", "add a formula"]
---

# Spreadsheets

Work with Excel workbooks using openpyxl and pandas.

## Read data

```python
import pandas as pd
df = pd.read_excel("budget.xlsx", sheet_name=None)
```

## Write formulas, not numbers

Put a formula in the cell so the workbook stays live:

```python
from openpyxl import load_workbook
wb = load_workbook("budget.xlsx")
ws = wb["Summary"]
ws["B10"] = "=SUM(B2:B9)"
wb.save("budget.xlsx")
```

Never compute a total in Python and paste the number in.

## Formatting

- Blue text for inputs, black for formulas.
- Use number formats for currency and percentages.
- Freeze the header row.

## Recalculate and check

openpyxl doesn't calculate formulas. Recalculate with LibreOffice and check that no cell shows
an error such as `#REF!` or `#DIV/0!`.
