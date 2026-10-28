---
title: Synapse — Who it's for
type: reference
project: 26-synapse
status: draft
updated: 2026-10-28
---

# Who Synapse is for

**TL;DR:** Three people, from the most common to the least. Design for the first, make sure the second never waits, and let the third go deeper without making the screen harder for the other two. Set by Sean, 2026-10-28: "the working model is me, but we need to make this entire app more user friendly."

| | Who | Knows | Most common? |
|---|---|---|---|
| **P1 · Newcomer** | A moderately technical, early AI user | Little about agentic workflows, harnesses, gates, formats or the words for them. Doesn't follow trends or practices | **Most** |
| **P2 · Practitioner** | A technically proficient non-developer, a mid-level AI user (Sean today) | Some agentic techniques, processes and workflows; still learning, "fumbling in the dark" at times | Moderately |
| **P3 · Expert** | A highly technical AI researcher or engineer | Agentic vocabulary, advanced views, context abstraction | **Least** |

## What each needs from a screen

- **P1** needs to know what the screen is for, what (if anything) needs them, and what happens if they do nothing. Every term of the trade carries its meaning on hover. A number that looks like a warning says whether it is one. Nothing asks them to judge a file, a hash or a manifest.
- **P2** needs what's waiting on them first, in the order that avoids collisions, with the context to decide in place: the doc a decision points to opens beside it, at the line. They read a little vocabulary and want to learn more of it, but never need it to act.
- **P3** needs the detail on request: ids, hashes, raw verdicts, the engine's own notes, the history behind a change. One step away, never on the first screen.

## How to use this

- **Design and copy:** a screen's first view is for P1 and P2. P3's detail lives behind a sheet, a toggle or a "details" row.
- **Reviews:** a visual review names who the screen is for and the journey it checks (`visual-qa.review` v4, `audience`). A review that judges only against what a change set out to do can call everything "met" (round 3, R4); the personas give it something a screen can fail.
- **Words:** one glossary, kept as data (`app/src/lib/glossary.ts`); screens show its meanings on hover, never as a list.
