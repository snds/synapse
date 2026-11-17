# Overlap

Overlap finds items in different sources that do the same job.
It also finds always-on rules that contradict each other.
It never merges anything: each cluster is a suggestion a person acts on.
This is Stage L item L2.7 ([plan 18 §4.4](../plan/18-workspace-layers.md#44-overlap-the-feature-sources-is-known-for), D233, T3).
The code is the `sy-overlap` crate; each cluster is an `overlap` record (`schemas/v1/overlap.schema.json`).

## How a cluster forms

Every pair of items of the same kind, from two different sources, is scored on five signals.
Each score runs from 0 to 1.

| Signal | What it compares | Agrees at |
|---|---|---|
| `name` | The names' words, or their letter triples for short names like `pdf` | 0.6 |
| `triggers` | Trigger phrases: a `triggers` list in the frontmatter, and phrases in double quotes in the description. Only when both items have some. | 0.3 |
| `description` | The descriptions' words, with rare words counting more | 0.25 |
| `embedding` | A fingerprint of the body: its words and word pairs, with rare ones counting more | 0.2 |
| `body-diff` | How many lines of each body line up with a line of the other, headings included. Two lines line up when they share at least two words and most of their words. | 0.3 |

- **A pair is linked when two or more signals agree.** Linked items form a cluster, so a cluster can hold three or more items.
- **Words are compared after a light trim**: common words are dropped, and "testing", "tests" and "test" count as one word.
- **The fingerprint is not a model.** It is a weighted word count, worked out on the machine, the same every run. It fills the schema's `embedding` slot until a local model is chosen.
- **Nothing reaches the network or a model.** The same input always gives the same clusters, in the same order, with the same ids.

The thresholds sit just above the highest score any unrelated pair reached on the planted corpus (see [X5](#exit-test-x5)).
They are fields of `Thresholds`, so a caller can change them.

## Conflicting rules

Two rules conflict when they are linked and one lines up with the other but says the opposite.
"Always squash the commits when you merge" and "Never squash the commits when you merge" line up, and one says do where the other says don't.
The cluster's `kind` is then `conflicting-rules`, and the screen shows both lines (`clash`).
The record keeps them too, in `contradicts.lines`, and a person can turn the cluster into "contradicts" links between the rules ([validity.md](validity.md#from-conflicting-rules-to-a-link), L7.4).

## How a cluster is ranked

1. **The order of preference** from the index of sources ([switches.md](switches.md)): a preference list first, then each source's place for that kind.
2. **Then evidence,** for members the order can't tell apart (same source rank, no preference list): more loads in the route log first, then the better verdict from the change evaluator, then the most recent change.

Members the index doesn't have go last, with a note.
`in_use` is the member an agent gets today: the first live one (`first_live`).

## The four recommendations

| Outcome | When |
|---|---|
| `retire` | Every member has evidence, and none of them loads (no loads, or a `dead` verdict). |
| `split-triggers` | Only the name, triggers or description agree. The bodies differ, so they do different jobs and only look alike. |
| `combine` | They do the same job, and some member has at least 40% of its lines that the first one lacks. The draft is built through chat by L2.8, quoting what it takes from each source. |
| `keep-first` | They do the same job, and the first one already says what the others say. Also used for conflicting rules: the first in the order wins until one is changed. |

Each recommendation comes with a plain reason of at most 300 characters.

## State, and never merging (T3)

- A new cluster is `open`, with no proposal.
- Only a person moves it on. `proposed` and `applied` name the proposal (`proposal`), as the schema asks.
- `carry` keeps a person's decision across runs: a cluster with the same id keeps its state, proposal, link proposal and first-found time. So a dismissed cluster stays dismissed.
- A cluster's id comes from its members, whatever their order: `ov-<first key's name>-<8 hex digits>`.

## Reading items

- `load::candidate(source, item, text)` turns a connector's item and its text into something overlap can compare.
- `load::folder(source, root)` reads a local folder the way the folder connector lists it ([connectors.md](connectors.md)).
- A git source is read from its read-only checkout, or from items fetched into a scratch folder. Overlap itself never fetches.

## Exit test X5

[`corpus/overlap/`](../../corpus/overlap/) holds three planted skill repos and an answer key.
The repos imitate common shapes (a team handbook with `triggers` lists, an engineering-practices set whose descriptions start "Use when", a set of document skills with `license` lines).
Their text was written for the test.

- **Planted:** 15 duplicates (one of them across all three repos, one a pair of rules), 3 look-alikes that should cluster with `split-triggers`, and 2 pairs of conflicting rules.
- **Near-misses:** 15 pairs that share a word or a topic but do different jobs. None may share a cluster.
- **Scoring:** a planted cluster is found when one cluster holds exactly its members. A cluster that matches nothing planted is false.
- **The bar:** recall of at least 0.9, and at most 10% false clusters.

Result on 2026-11-16: **19 of 20 found (0.95), 0 false clusters, no near-miss clustered.**
The one miss is the look-alike pair `doc-writing` and `doc-coauthoring`: only their descriptions agree.

Run it with `cargo test -p sy-overlap --test x5 -- --nocapture` to see the scorecard.
CI runs it in the checks job.

## What later items build on

- **SY-24, the Overlaps screen** (built in L2.9): one row per cluster from `detect`. A Candidate Card per member, in ranked order, with its source and evidence. `in_use` marks the one in use. The recommendation and its reason. `why` lists each agreeing signal with what matched (shared words, headings, lines). `clash` gives the two lines for conflicting rules. `compare` answers "why aren't these two a cluster?".
- **SY-24's actions:** "keep the first" is a preference list (`switches::prefer`) plus switching the rest off; a person's reorder is `switches::prefer`. Each goes through review as a proposal.
- **L2.8, combine through chat (built):** starts from a duplicate cluster. The draft quotes what it takes from each member, and becomes one proposal ([combine.md](combine.md)).
- **L2.9:** stores each run's records and calls `carry` with the last run's, so decisions stick.
- **L7.4, "contradicts" links (built):** `contradicts::propose` turns a `conflicting-rules` cluster into a proposal that links the rules ([validity.md](validity.md)).
- **Evidence:** the route log's loads and the change evaluator's verdicts are passed in as `EvidenceMap`. Nothing fills it yet; until then members rank by the order of preference alone.
