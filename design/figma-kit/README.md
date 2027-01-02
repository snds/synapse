# Synapse Stage L — Figma screen kit and brief

How screens in "Synapse — Stage L designs" (`jXXqmUoZj53qcoYZEqMdrz`) are built. Every agent drawing screens reads this file in full first.

## Read first

- `docs/stage-l/DESIGN-L.md`: the places, the screen inventory (SY-xx), the journeys mapped to screens, and the tray (§2a).
- `docs/plan/18b-journeys.md`: J1–J7. Each lane says what the person wants, what they see, what the chat does, and the risk.
- `docs/plan/18-workspace-layers.md`: what each layer does (Sources §4, Workspace §5, Coordination §6 with sync §6.5, Onboarding §7).
- `docs/plan/18a-starter-personas.md`: for the onboarding screens.

## Rules (non-negotiable)

1. **Designed for the user (D268).** Start each screen from its job in the journeys: what the person is trying to do and what they need to see first. Earlier patterns (the 2026-11 Synapse redesign, other apps) may be used only where they still serve that job best, never by default. Under every screen, `note(frame, text)` writes one paragraph: the screen's ID and name, its job, what it shows first and why, and, where relevant, what it keeps from or changes in an earlier pattern and why.
2. **Real Unicron parts only.** Every control is an instance of a library component (`inst()`), never drawn shapes. Layout frames (`box()`) are allowed, and so is text with Unicron text styles (`txt()`). Fills and strokes on frames bind to theme variables (`paint()`), never raw colours. If a part you need does not exist, stop and report it as a gap; don't draw a fake.
3. **Real data.** Use Sean's real workspace context: `snds/workspace` on `main`, projects such as 26-synapse, 29-unicron, 32-warpcore and 28-lockdown, sources such as `obra/superpowers`, `anthropics/skills`, `anthropics/knowledge-work-plugins` and `skills.sh`, the agent apps Claude Code, Codex and Cursor, the machines Voyager-2 (Personal MacBook Pro), Work MBP and the Windows PC, the Unraid home server, and real skill names (`figma-use`, `session-end`, `close-out`). No lorem ipsum, and no fake brand names.
4. **Plain language.** Labels and body text are short, ordinary words, written for someone who uses agents but isn't an engineer. Expand any jargon the first time it appears.
4a. **State and actions, not reasons (D271).** Don't put explanations of how or why the product works into the UI. Show what is true and what the person can do. Rationale goes in the screen's note, not on the screen.
5. **One Needs You block (purple since Unicron 3) per screen at most.** Status never rides on colour alone: a badge or status always carries a word.
6. **Frames:** 1440 × 900 desktop (`screen()`) and 393 × 852 phone. Name each `SY-xx Name / graphite`. Place screens left to right on your page, starting at x = 0, y = 0, with x stepping 1540 per screen. A second row starts at y = 1300. Stone copies are made later by the lead agent; draw graphite only.
7. **Dialogs and overlays:** draw the underlying screen, then a full-frame rectangle filled with `surface/scrim` at 60% opacity, then a Dialog instance centred on top.
8. **Small, retryable calls.** Two or three screens per `use_figma` call at most. Paste `kit.js` at the top of every call; it is self-contained. Return the created frame IDs. If a call errors, it rolled back, so fix the error and retry.
9. **Check your work.** After each screen, take a screenshot (`get_screenshot` with `maxDimension` 900). Look for clipped or overflowing text, empty areas, misaligned columns, and wrong variants. Fix before moving on. Ask yourself whether the screen does its job at a glance.
10. **Stay on your page.** Only touch the pages assigned to you. Never edit the local components (`local/*` on page `01 Shell and spine`) or another agent's page. If a shared part needs a change, report it.

## The kit (`kit.js`)

- `screen(name, x, y, {chat, nav})` → `{f, main}`: the shell (sidebar, top bar, and the chat panel when `chat` is true) with a vertical content column, `main`. The column is 1208 wide, or 848 with chat open. `nav` highlights a place: Overview, Sources, Workspace, Harnesses, Checks, Coordination, Devices, Personas & access, or Settings.
- `header(parent, overline, title, purpose, action)`: the page header, with an optional primary action label.
- `inst(componentName, variantName, props)`: a library instance. Variant names must match exactly; the error message lists the options. Single components take `null` as the variant.
- `box(dir, name, {gap, pad})`: an auto-layout frame with no fill. After `appendChild`, set `layoutSizingHorizontal = 'FILL'` where needed.
- `txt(parent, chars, style, colorVar, {fill})`: text with a Unicron text style and a bound colour.
- `paint(varName)`: a bound paint, for frame fills and strokes.
- `icon(name)`: an icon instance. The names are in `K.icons`.
- `note(frame, text)`: the design note placed under a frame.

Variant names you'll need:
- **List Row:** `Layout=Inline|Message, State=Default|Selected, Tone=Neutral|Live, Meta style=Label|Plain`. Message rows exist only with `Meta style=Label`. Props: Index, Title, Meta, Status, Sender, Subject, Preview, Time, `Show index`, `Show progress`, Unread.
- **Button:** `Kind=Primary|Secondary|On needs-you|On needs-you outline|On needs-you text|Critical, Size=M|S`. Props: Label, `Show icon`, Icon (an instance-swap ID).
- **Badge:** `Tone=Neutral|Primary|Live|Needs you|Critical`. Props: Label, `Show dot`.
- **Table Cell:** `Kind=Header|Body, Density=Default|Compact`. Prop: Text. A table is horizontal rows of cells; fix the widths of the first and last columns and FILL the middle.
- **Tree Row:** `Level=0|1|2, State=Default|Selected`. Prop: Name.
- **Graph Node:** `Kind=Read|Step|Gate|Tool, State=Idle|Ran|Skipped|Blocked|Selected`. Prop: Title.
- **Graph Edge:** `Kind=Context|Tool|Check, State=Idle|Ran|Pulse`.
- **Dialog:** `Size=M|L, Tone=Default|Critical`. Props: Title, Overline. Replace the body slot's text with your content, or append frames to the dialog's `Body`.
- **Candidate Card:** `State=Default|Recommended`. **QR Block:** `State=Live|Expired`. **Checkbox:** `State=Off|On|Mixed`. **Step:** `State=Done|Current|Next`. **Segment:** `State=Default|Active`. **Diff Line:** `Kind=Added|Removed|Context`. **Toggle:** `State=On|Off`. **Text Field:** `State=Default|Focus|Error`. **Banner:** `Tone=Critical|Info`. **Chat Message:** `Role=User|Agent`. **Field Row:** `Size=Default|Display|Stacked`. **Top Tab** and **Filter Chip:** `State=Default|Active`.
- **Single components:** Metric (Label, Value, Delta), Needs You (Title, Body), Section Header (Title, Count, `Show count`), Empty State (Overline, Title, Body, `Show action`), Toggle Row, Composer (Placeholder), Sheet Header, Artifact Card, Scope Header (Scope), Stepper, Segmented Control, Diff Block, Code Block, Safety Phrase, Menu, Minimap, App Lockup (Name, Initial, `Show name`).

## Reference screens

- `SY-10 Overview` on page `02 Overview and checks` (node `4:223`), with its note underneath.
- `SY-01 Shell` on page `01 Shell and spine` (node `6:377`).

Match their spacing (40 px page padding, 32 px between blocks), their density, and the voice of their notes.
