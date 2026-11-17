---
name: reproducibility-check
description: "Checks that an analysis can be run again: the query or notebook is saved, the data source and its date are noted, and the numbers come out the same on a re-run. Use before sharing any number, chart or analysis."
metadata:
  tier: cross-cutting
  triggers: "reproducibility, can this be re-run, check the analysis, re-run the numbers, before sharing numbers"
---

# The reproducibility check

An analysis that can't be run again can't be trusted or updated. Before sharing one, check all four.

1. **The code is saved.** The query, script or notebook that made every number is saved in the workspace or its repository, not only in a chat or a scratch window. Note its path.
2. **The data is named and dated.** Note the source (the database, table, file or link) and when it was read, such as `orders table, read 2026-03-14`. If the data changes over time, note any filters or snapshot used.
3. **It runs from the start.** Run the saved code from a clean start, not from a session that already had things loaded.
4. **The numbers match.** The re-run gives the same numbers as the ones being shared. If they differ, find out why before sharing.

## Record it

Add a row to `06-context/analysis-log.md` if the workspace keeps one: the date, the question, the code's path, the data and its date, and the result.

## When it can't pass

Say so when you share it: "not reproducible yet, because …". Don't share it as final.
