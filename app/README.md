# app/ — the desktop app's interface

**Today (Stage 2):** the window of the tray service (D91). Every screen reads your workspace through the service's local API (D96); the app no longer opens the index itself. In a plain browser, the same calls answer from sample data, marked "Sample". What's left: [the Stage 2 checklist](https://github.com/snds/workspace/blob/main/07-projects/26-synapse/stage-2-checklist.md) in Sean's workspace.

Run the app (it reads `~/Projects/workspace`, or the `workspace` set in `settings.json` in the app's data folder):

```bash
cd /Users/sean.sands/Projects/synapse/app && npm install && npm run tauri dev
```

Or only the interface, in a browser on sample data:

```bash
cd /Users/sean.sands/Projects/synapse/app && npm run dev
```

Then open http://localhost:1430. Press ⌘K (Ctrl+K on Windows) for the command palette.

Always run Tauri through `npm run tauri`. It passes the app's name from the brand file to Tauri, so the name is never written in `tauri.conf.json` (D37).

## Screenshots

`npm run shots` takes a picture of every screen on sample data, at 1440×900 and 390×844, in light and dark (light is the stone ground, dark is graphite). It builds the working tree first, so the pictures show the code as it stands. They go to `.shots/` here, which git ignores, or to the folder you name:

```bash
npm run shots -- --out /tmp/before                  # every screen
npm run shots -- --out /tmp/after --only settings   # only screens whose name contains "settings"
npm run shots -- --out /tmp/m --viewport medium     # 768×1024; `short` is 844×390, a phone on its side
npm run shots -- --out /tmp/s --size 960x600        # any other size
npm run shots -- --out /tmp/r --reduced-motion      # with less motion asked for
npm run shots -- --sean --only personas --out <folder>   # the pictures Sean is sent, for one area
```

- **The screens** are listed once, a file per place, in `scripts/screens/` (`checks.mjs`, `knowledge.mjs`, `shell.mjs` and so on). `scripts/screens.mjs` joins them in a fixed order and says what an entry holds. The accessibility check (`npm run a11y`) walks the same list, so a new screen is added once, to its place's file, and gets both.
- **The sample's two interruptions** (the preferences question, an agent's call) are pictured, then answered, and each screen is reached in that same window. The accessibility check walks the same way and checks the interruptions too (`scripts/headless.mjs`).
- **Files** are named `<screen>-<viewport>-<light|dark>.png`. `shots.json` lists them, with any error the page logged.
- **`--sean`** takes only the screens whose entry has `sean` (an area and a screen name), at twice the pixels, phone and desktop, stone and graphite, as `<drawn|undrawn>/<area>--<screen>__<phone|desktop>__<graphite|stone>.png`. A size Figma draws the screen at goes to `drawn/`.
- **An entry may say where it exists**: `minWidth: 1024` (the open sidebar's menu), `maxWidth: 599` (the phone's chrome), or `viewport: { width, height }` (the medium width's drawer). A run at another size leaves the entry out.
- **It only takes pictures.** Nothing passes or fails on how a screen looks. The command fails only when a screen doesn't load, or a dialog still covers it.
- `node scripts/shots.mjs --help` lists every option.

## Sample cases

In a plain browser the app answers from sample data, and the ordinary sample never fails and never keeps you waiting. A sample case shows the states it can't reach:

```js
window.syDev.sample("loading")            // the workspace's reads never answer
window.syDev.sample("failed:overview")    // only the reads named fail
window.syDev.sample()                     // back to the ordinary sample
window.syDev.calls()                      // the methods asked since the case was set
```

Setting a case starts every read again with no reload, so the sample's questions stay answered. `src/mock/cases.ts` has the cases any place can use and says how one is written; each lane of the 2026-11 rebuild adds its own in `src/mock/lane-a.ts`, `lane-b.ts` or `lane-c.ts`, never in `src/mock/data.ts`. A screen's entry in `scripts/screens/` can name a case (`sample: "loading"`); the pictures and the accessibility check set it while that screen is up and clear it after.

## Tests

`npm test` runs every `*.test.ts` under `src/lib/`, `src/shared/` and `src/places/` in plain Node, with no browser. The script quotes its patterns, so Node finds the files itself and the list is the same in every shell. A file under test imports only `.ts` files by their relative path (Node strips the types and nothing else), so it has no React and no `@unicron/ui` in it. Two tests read the screens' source instead of running it: the counts' grammar (`grammar.test.ts`) and the controls' rules (`controls.test.ts`). Both read every `.tsx` under `src/`, and each fails if it finds none under `places/`, so moving a screen can't leave a rule reading nothing.

## What's in it

| Piece | Source |
|---|---|
| Stack | React 19, TypeScript, Vite, Tailwind v4, and Unicron, the shared design system (D89, D90) |
| Components | `@unicron/ui` 1.1.1-pre.1 (shadcn/ui on Base UI, IBM Carbon icons drawn as inline SVG, Geist and Geist Mono). **Vendored:** `@unicron/ui` is a pre-release tarball packed from snds/unicron's `claude/stage-l-layout` branch (the switch's edge, the sidebar's foot and the switcher's chevron from the Stage L layout review), and `@unicron/tokens` is the 1.1.0 release tarball; both are in `vendor/unicron/`, and both dependency lines and the `overrides` entry for `@unicron/tokens` point at them with the same `file:` path, so `npm ci` needs no release to exist. Swap to the `@unicron/ui` and `@unicron/tokens` release URLs when Unicron publishes them, and delete `vendor/unicron/`. Change the lock only with `npx -y npm@11 install`. Toasts come from `@unicron/ui` (`toast`), not from `sonner`: Unicron's toaster no longer hears sonner's own. |
| Colors | `@unicron/tokens` 1.1.0. The app's theme is the `data-theme` attribute on `<html>`, written once in `index.html` (`Shell.tsx` keeps it there). The `dark` class is the graphite ground and its absence stone; the setting keeps its stored values (`light`, `dark`, `system`), shown as Stone, Graphite and System, and is remembered. Synapse's own layer is `src/app-extension.css`. Its first block is the app's theme, the 28 theme slots for both grounds, with the values Unicron 1.0 shipped for this app (Unicron 1.1 ships no app's theme; each app declares its own); Unicron's `unicron-contrast` measures it (`npm run contrast`, in CI), and the misses it reports, each with its reason, are in `src/contrast-exceptions.json`. After that, `brand` is Unicron's `primary-soft` and `primary-text`, `danger` its `critical-soft` and `critical-text`, the five persona marks are swatches, and warning, caution, info, positive and neutral stay on Unicron's hue angles (passed is `positive`, not `success`, because Unicron has its own `success` role). **Its small text takes Unicron's small-text inks** (Synapse 1, decided 2026-11-16): the accessibility check holds text under 16px to APCA Lc 75, Figma's label and coloured inks are solved to Lc 60, and Unicron 1.1 ships `small-label`, `small-primary`, `small-critical` and `small-live` at Lc 75 and 4.5:1. The layer points the text utilities (and the alias the overline and meta roles read) at them; it redefines no core role and mixes nothing. Fills, marks and edges keep Figma's colours ([decided changes](../docs/plan/19-decided-changes-2026-11.md)). |
| Design-system ratchet | `@snds/dsa` (`dsa.config.json`; `npm run ds:scan`, `ds:patterns`, `ds:ratchet`). The baseline, `.dsa/baseline.json`, holds 2 class overrides on Unicron components and 3 look-alikes; CI fails if a count grows. |
| The app's name | Read from `../brand/brand.json`, never written in code (D37) |
| Layout | Fontface's (D84): places, the main view, and an inspector for the selection, on one 52px top row |
| Shell | `src-tauri/` (crate `sy-app`): Tauri 2. Its `api` command forwards a call to the service's local API only for methods on its allow-list (threat T2), and it starts the service when it isn't running. On macOS the window has no separate title bar; `src/components/TitleBar.tsx` makes the top row work as one, on Fontface's pattern. |
| Places | TanStack Router, hash addresses, the selection and filter in the address. Each place has a folder, `src/places/<place>/`: `route.ts` is its path and the parameters it reads (plain functions, tested by `npm test`), and `index.ts` its view. `src/router.tsx` only wires them. Any place can also show a peek (`peek=<kind>:<id>`) and focus (`focus=1`); `src/shared/search-params.ts` reads both. A place declares the kinds of peek it owns in `src/places/<place>/peek.tsx`, and `src/shared/peek/` finds them. A section with a list uses `src/shared/list-detail/` (the list beside its detail, the views row, what is selected in the address). Older addresses land where their screen lives now (`/apps` and Settings' Personas and Agent apps sections go to `/agents` and `/personas`). |
| Shared data | `src/shared/`: the sidebar's counts and marks (`nav-counts.ts`), what waits on you and which of it shows first (`needs-you.ts`), what is running now (`live.ts`), and History's one list (`activity.ts`). Each is a plain function with tests; `hooks.ts` feeds them from the reads the app already makes. |
| Data | `src/lib/engine.ts`: `api()` calls the service through TanStack Query, and the screens refresh on its events. Types in `src/generated/` come from the Rust crates. Sample data (`src/mock/data.ts`) answers the same calls in a plain browser, and sample cases show its other states (above). |

## What building it found

1. **Grid children must be layout, not overlays.** The notification area (Sonner's `<section>`) rendered inside the three-column grid, wrapped into a second row and squeezed the app to 764 of 900px. The palette and toaster now sit outside the grid.
2. _(Before Unicron; the Emphasis Engine theme is retired for Synapse, D90.)_ ~~**Emphasis Engine's shadcn export made dark-mode `accent` the same color as `card` and `popover`.**~~ **Resolved 2026-10-15.** The engine had already fixed it upstream (its parity output, `f8ac8ba`), and a separate session added a guard test (`d527149`). With the regenerated theme, dark accent is `#21252d` on card and popover `#151920`, and the stopgap is gone.
3. ~~**Base UI's dialog moves focus itself.**~~ **Fixed in the shell.** `autoFocus` landed a moment late, so the first keystrokes were lost. The palette now names its input as the dialog's `initialFocus`, and typing straight after ⌘K lands every character.
4. ~~**Fontface's dialog imports its title bar.**~~ **Fixed in the shell**, given up with the move to Unicron, then **fixed upstream** (Unicron 0.5, snds/unicron#7): every dialog, sheet and the palette pass `TitleBarDragStrip` as `beforeContent`, so the window still moves while one is open.
5. ~~**The icon font is 5.4 MB,** the full Material Symbols set (the same in Fontface). In a browser, icons show a moment after a reload, while it loads.~~ **Gone with Unicron 1.0 (2026-11-14).** Icons are IBM Carbon, drawn as inline SVG from a curated set, so no icon font loads and an icon shows with its first paint. The names changed with it: `npx unicron-codemod icons src` renamed them once (it must not run twice), and `node_modules/@unicron/ui/codemod/MAPPING.md` has the map.
6. **The bundle's visible name is a Tauri setting (`productName`).** Written into `tauri.conf.json`, it would break D37. `npm run tauri` passes it from the brand file at build time instead, and the bundle comes out as the brand's name.
7. ~~**The JavaScript is one 600 kB file.**~~ **Split:** the Library (CodeMirror) and the graph (three.js) load when first opened, so the first load stays at about 675 kB.

8. **Turning on the engine's accessibility switches** fixes what shadcn parity leaves under the standard:

   | Pair | Before | After |
   |---|---|---|
   | Light focus ring, drawn at shadcn's 50%, against card | 2.56:1 | **3.00:1** |
   | Field borders against the background | about 1.3:1 | **3.01:1** light, **3.38:1** dark |
   | Muted text against muted | 4.51:1 light, 5.92:1 dark | 4.51:1 light, **7.54:1** dark |

   The dark ring at 50% measures 2.97:1 by browser-style compositing, a hair under 3:1. That's worth a small margin in the engine.

9. **The move onto Unicron (D89, D90), measured.** Status text on every surface it sits on (its own tint, background, card, sidebar, selected rows), read back from the rendered page:

   | | Light | Dark |
   |---|---|---|
   | Status text, worst pair | 5.61:1 (success) | 8.00:1 (danger) |
   | Muted text on selected rows | 6.65:1 | 6.07:1 |

   Every status value sits inside the sRGB gamut for every hue, so browsers don't clip it.
10. **Three gaps in Unicron 0.1.0's core, corrected in Synapse's layer and proposed upstream** (snds/unicron#6). **All fixed upstream by Unicron 0.7 and tokens 0.4, and the corrections are gone** (contrast is now APCA first; see [STAGE-2.md](../docs/stage-2/STAGE-2.md), item 1):
    - Muted text (neutral.500) is 4.39:1 on the sidebar and 4.06:1 on accent, under 4.5:1. Synapse uses neutral.600 in light mode.
    - The focus ring, drawn at 50%, is 1.54:1 light and 1.88:1 dark, under 3:1. Synapse re-points `--ring` to neutral.900 (light) and neutral.200 (dark): 3.39:1 and 4.07:1 or more.
    - A pressed toggle's muted fill is about 1.1:1 against the background. Health's filters use the primary fill when pressed.
11. **`next-themes` renders a `<script>`,** which React 19 reports as an error in development. Synapse sets the `dark` class itself, which is all Unicron needs, and passes its setting to Unicron's toaster.
12. **`@snds/dsa` installs from git and builds with pnpm.** An npm consumer needs pnpm on the path for that one step (CI runs `corepack enable`). A release tarball, like Unicron's, would remove the need.

## Checked

- Light and dark, following the OS or set by hand
- Every command from the keyboard, including the theme switch and navigation
- A visible focus ring
- No console errors
- `tsc` and `vite build` clean
- On Unicron: Home and Health in both themes, the severity filter, the remembered theme, and no console errors
- On Unicron 1.0 (2026-11-14, in Chrome on sample data): all 55 screen states on the stone and the graphite ground, by the accessibility check and by eye from the pictures; the three theme chips by pointer and by arrow keys; no icon without a drawing on any screen. Not checked: the Mac app's WebKit (`scripts/webkit-shot.swift` needs a Mac)
- In the bundled app (`npm run tauri build -- --debug --bundles app`): the interface reached the engine and got the live workspace back, matching `sy index`
- Routes, filters and the selection surviving a reload, in a browser
