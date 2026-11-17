---
name: claim-ledger
description: "Keeps a table of every claim a piece of research makes, each with its source, where the quote is and how sure we are, and checks that no claim lacks a source. Use while researching, and before research is called done."
metadata:
  tier: cross-cutting
  triggers: "claim ledger, track claims, every claim has a source, check the claims, cite sources"
---

# The claim ledger

A **claim** is anything stated as true: a fact, a number, a finding, a quote.
The ledger is a table of every claim in a piece of research, kept beside the work as `claims.md`.

## The table

```markdown
| # | Claim | Source | Where in the source | Confidence |
|---|---|---|---|---|
| 1 | The survey had 412 responses. | Smith 2024, *Annual survey* | p. 3, table 1 | High |
| 2 | Most users skip onboarding. | Team interviews, 2025-03 | notes, interview 4 | Low: 1 of 6 said so |
```

- **Claim:** one claim per row, in your own words.
- **Source:** enough to find it again: author, title, date, and a link if there is one.
- **Where:** the page, section, timestamp or table, so anyone can check the exact place.
- **Confidence:** High, Medium or Low, with a few words on why when it isn't High.

Add the row when you write the claim, not afterwards.

## The check

Before the research is done:

1. **Every claim in the writing has a row.** Read the draft and match each claim to the table.
2. **Every row has a source and a place.** A row without one is unsourced.
3. **Unsourced claims are fixed:** find the source, soften the wording to say it's unconfirmed, or cut the claim.
4. **Low-confidence claims read as such** in the writing ("one interview suggested …", not "users …").

Report the result: how many claims, how many sourced, and what was cut or softened.
