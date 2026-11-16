# 18 · Decided changes, 2026-11-16

_Claude Opus 5.5 · Claude Code (cloud), 2026-11-16. Sean delegated the open questions of the
Unicron 1.0 rebuild; they were decided on his behalf
(`07-projects/29-unicron/impl-2026-11/rebuild-questions-decided.md` in the workspace, section
Synapse). This page says what was built for each "Change" and where its test is. The "Keep"
answers needed no code._

**In short.** The app declares its own theme (Unicron 1.1 ships none), runs on the Unicron
1.1.0-pre.1 tarballs with Unicron's contrast check in CI, and has the nine changed answers built,
plus the three rules the four apps settled together.

## The theme and the move to 1.1

- **Theme (Unicron 1).** The 28 theme slots, both grounds, are the first block of
  `app/src/app-extension.css`, with the values Unicron 1.0 shipped for this app. Nothing looks
  different (pictures compared before and after). `npm run contrast` runs `unicron-contrast` on it
  in CI; the misses it names, each with its reason, are in `app/src/contrast-exceptions.json`.
- **1.1.0-pre.1.** Vendored in `app/vendor/unicron/`; swap to the release URLs when Unicron 1.1 is
  released, and delete the folder. Five icons that left the core's set are registered with their
  1.0 drawings (`app/src/app-icons.ts`).

## Each change

| Ref | What was built | Where | Test |
|---|---|---|---|
| Synapse 1 | Small text takes Unicron 1.1's small-text inks; the TEMPORARY block and its mixes are gone | `app/src/app-extension.css` | `lib/app-extension.test.ts`; `npm run a11y` (Lc 75 under 16px) |
| Synapse 4 | The desktop block shows on every place only for an agent's call; what can wait shows its block on the Overview and a needs-you count beside its place (Checks, Harnesses, Projects, Settings). A held run counts where its Decide goes: in a project that is here, on Projects; with no project, or one not here, on Harnesses | `shared/needs-you.ts` (`blockShows`), `shared/nav-counts.ts` (`waiting`), `shell/WaitingBlock.tsx`, `shell/Sidebar.tsx` | `needs-you.test.ts`, `nav-counts.test.ts`; screens "Shell: needs-you block" and "Shell: needs-you counts" |
| Synapse 10 | Toasts on a phone sit 8 above the strip (Unicron's toaster) | no app code | screen "Phone: a toast above the strip" |
| Synapse 11 | Persona blue is swatch 09, rose is plum 11; the colour menu names each swatch ("Plum") | `app-extension.css`, `lib/prefs-words.ts`, `places/personas/PersonaDialog.tsx` | `lib/prefs.test.ts`, `lib/app-extension.test.ts` |
| Synapse 16 | The phone strip leaves out what the place on screen lists, as the desktop block does; a call always shows | `shell/phone/stripWords.ts` (`stripOwn`), `Strip.tsx` | `stripWords.test.ts` |
| Synapse 17 | Rows that wait on you: secondary buttons at the default 40, on the Overview (phone too) and in the Now sheet (Answer, Review, Decide, Stop) | `places/overview/OverviewView.tsx`, `shell/phone/NowSheet.tsx` | `lib/controls.test.ts` |
| Synapse 18 | The arguments sit between the question and the answers (`AgentPrompt details`); "Timed out", Unicron's word, everywhere | `shell/ask-first/AskFirst.tsx`, `lib/approvals.ts` | `lib/approvals.test.ts` (held to the core's word) |
| Synapse 21 | Swipe tile "Fix"; the menu and a screen reader say "Fix with Claude Code" (`menuLabel`) | `places/checks/ChecksView.tsx`, `shared/row-actions/model.ts` | `row-actions/model.test.ts` |
| Synapse 23 | Approve and reject toasts name the thing: "Approved Fix 1 issue in 1 file" | `shared/review/model.ts` (`decidedWords`), `ProposalReview.tsx` | `shared/review/model.test.ts` |

## The three settled rules

- **Clock time in rows.** Today the time (`14:26`), this week the weekday (`Mon 14:26`), older
  the date (`Nov 3`); how long ago is the time's tooltip. `lib/clock-time.ts`,
  `shared/ClockTime.tsx`; used in the rows of Fixes, Harnesses' Review and Proposed, Projects,
  the Overview's projects, Knowledge's recent files, Imports, Scorecards, Tools, identities, the
  access log, upkeep, and Projects' held runs, session events, worktrees and tickets. The command
  palette's project rows show the clock time without the tooltip: an option in a listbox can't hold
  one. Projects' "Last time" line keeps "today" and "yesterday": the session log gives a date
  without a time, and a clock time would make one up. Test: `lib/clock-time.test.ts`.
- **Counts in three digits** (`012`) in overlines, chips, badges and meta lines (the Overview's
  metric lines too: `1,899 TYPED // 000 UNKNOWN`, `003 ACCOUNTS`), as Unicron 1.1's
  `formatCount` writes them; sentences keep plain numbers. `count3` in `shell/status.ts` (the
  pure files) and `formatNavCount` (the screens). Test: `shell/nav.test.ts` holds `count3` equal
  to the core's own.
- **The needs-you rule** is Synapse 4 above.

## Changed from the decision, and why

- **Synapse 1.** The decision deletes the TEMPORARY block. Done, but the app still has to say that
  its small text takes the new inks: Unicron's own parts draw labels and coloured text in the
  Lc 60 inks, and the check holds text under 16px to Lc 75. So the layer points the text
  utilities (`text-text-label`, `text-primary-text`, `text-critical-text`, `text-secondary-live`
  and their aliases) and the `--muted-foreground` alias at Unicron's `small-*` inks. No core role
  is redefined and nothing is mixed in the app. A core switch for "small text at Lc 75" would let
  the app drop even this.
- **Synapse 4.** The phone strip keeps showing what waits (Synapse 6 keeps its yellow; Synapse 16
  narrows it). It is one row of the bottom chrome, not the 160 px the decision is about.
- **Ask first's own announcement.** 1.1's `AgentPrompt` says the time left at 60 seconds by
  itself. The app already says every waiting call at 60, 30 and 10 seconds, with the layer open
  or not, so the prompt's own is off (`announceAt={[]}`), or the open call would be said twice.
- **The Overview's hero** keeps the two digits Figma draws (`06`): it is a display number, and the
  three-digit rule names overlines, chips, badges and meta lines.
- **The persona colour menu** got a 44 px hit area on touch: the new screen that pictures it showed
  its 32 px swatches under the phone's touch floor (an older gap).
