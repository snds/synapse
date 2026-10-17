# Stage 1 scorecard

**Snapshot:** T1b (workspace commit `0f46578`, 2158 files).
**Engine:** `c5ce087`. **Run:** 2026-10-16T17:27:51-07:00. **Result:** 8 of 8 exit tests pass.

| # | Test | Target | Measure | Result | Detail |
|---|---|---|---|---|---|
| E1 | Validator parity | 100%; every difference explained | 510 / 510 found (100.0%) | pass | frontmatter: 0 validator findings, 0 missed; tools: 1 validator findings, 0 missed; skills-ref (as found): 344 validator findings, 0 missed; skills-ref (D51 layout): 52 validator findings, 0 missed; skills-ref (planted): 65 validator findings, 0 missed; integrity: 1 validator findings, 0 missed; integrity (planted): 40 validator findings, 0 missed; frontmatter (planted): 7 validator findings, 0 missed |
| E2 | Routing equivalence | 100% identical | 5488 / 5488 identical | pass |  |
| E3 | Full index | under 3 s | 799 ms | pass | 2158 files, best of three |
| E4 | One-file update | under 100 ms | 1 ms | pass | the changed file, as the watcher sends it; best of three; 40 ms including starting the command. A full re-walk that finds it takes 100 ms |
| E5 | Load-set answer | under 50 ms | 1.314 ms at most | pass | 0.336 ms on average over the oracle's requests |
| E6 | Byte safety | 0 files | 0 files changed outside the edit | pass | 2109 text files (1018 frontmatter edits, 1091 text edits), 24 binary files refused |
| E7 | Name ledger in the engine | identical | identical | pass | --write output: byte-identical (9250 bytes) |
| E8 | Windows | passes | success | pass | CI run 38986033020 on c5ce087 |

_Made by `scripts/scorecard.py`. Counts and timings only: the snapshot's paths stay on Sean's Mac._
