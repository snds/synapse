---
name: csv-cleanup
description: Clean a messy CSV export with pandas. Fix column names, types, dates and duplicates, and report every row that was dropped or changed.
triggers: ["clean this csv", "messy export", "dedupe rows", "fix the dates"]
---

# CSV cleanup

Turn a messy export into a tidy table, and say exactly what changed.

## Load it carefully

```python
import pandas as pd
df = pd.read_csv("export.csv", dtype=str, keep_default_na=False)
```

Read everything as text first, so nothing is converted by surprise.

## Clean

- Column names: lower case, underscores, no spaces.
- Dates: parse with an explicit format; collect the rows that fail.
- Numbers: strip currency signs and thousands separators before converting.
- Duplicates: decide which columns make a row unique, then drop the repeats.

## Report

Write a short report: rows in, rows out, and each row dropped or changed with the reason.
Never drop rows silently.
