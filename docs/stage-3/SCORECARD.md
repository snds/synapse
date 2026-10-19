# Stage 3 scorecard

**Snapshot:** t1c-workspace (workspace commit `2ff55d4048f37d883882125bfb1b32c8d718b1de`, 2194 files).
**Engine:** `d955464`. **Run:** 2026-10-18T22:04:46-07:00. **Result:** 6 of 12 exit tests pass, 4 wait for something outside the code.

| # | Test | Target | Measure | Result | Detail |
|---|---|---|---|---|---|
| C1 | Coverage | 100% accounted for; 99% mapped | 100.0% accounted for, 100.0% mapped | pass | 2194 files, 10 links, dialect snds-workspace |
| C2 | Edge fidelity | 99% hard, 97% soft | recall 100.0% hard, 100.0% soft; precision 100.0% (5573 edges in the source, 5573 in the output) | pass |  |
| C3 | Structural validity | 0 errors | the import: 52 critical or high issues in the output, 52 of them already in the source; 10 T2 workspaces made: 0 errors | **FAIL** | An import that only copies keeps the source's own errors; Import's fixes are meant to clear them. |
| C4 | Routing and close-out | 95% exact; 0 late | 5488 of 5488 load sets the same (100.0%); 0 with a foundation later than the source put it; 5488 of 5488 lens sets the same (100.0%) | pass | The source itself loads a foundation after another skill in 174 requests. |
| C5 | Token cost | no rise above 5% | floor 7474 → 7474, median 2821 → 2821, p95 15054 → 15054, largest 26356 → 26356 | pass | Tokens are a quarter of the bytes; load sets are the baseline's requests. |
| C6 | Determinism and idempotence | identical; 0 new | the source planned twice: identical; 0 plan changes and 0 new mechanical fixes on importing the output again | pass | The output keeps the source's own mechanical fixes, on 2701 files: a copy doesn't apply them. |
| C7 | Scanner recall and precision | 90% and 80% | 100% recall and precision | pass | T3: PASS; T3 on T2: PASS (7 planted defects per workspace). The rules alone; the agents' recall is measured with the deep scan. |
| C8 | Scan stability | 90% shared | waiting | waiting | two deep scans of the same snapshot; they cost model use, so they run on Sean's go |
| C9 | The Create gate | no high or critical | the rule checks: 0 high or critical across 10 T2 workspaces | waiting | the deep scan of each waits for Sean's go (model use) |
| C10 | Task equivalence | 90% equal or better | waiting | waiting | an agent runs real tasks against source and output, graded with Sean's spot checks, once per release |
| C11 | Reach and install safety | 100%; identical after uninstall | install then uninstall: every file as it was | waiting | install safety (metric 19) passes in tests; reach (metric 18) waits for the live test signal, which starts each app |
| C12 | wsx parity | every contract met | 9 of 11 promises met | **FAIL** | the library's pull and adapt, and the MCP server (Stage 5), are open; project 18 stays the reference |

_Made by `scripts/scorecard.py`. Counts and timings only: the snapshot's paths stay on Sean's Mac._
