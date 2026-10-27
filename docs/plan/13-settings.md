---
title: Settings, redesigned around the person
type: plan
project: 26-synapse
status: built 2026-10-27 in the app (sample data for the parts the engine can't write yet); D149–D153 proposed for Sean's review; D149's sync answered by Sean 2026-10-27
updated: 2026-10-27
---

# Settings, redesigned around the person

**TL;DR:** Settings was a window onto the workspace's files: mostly read-only, organised by where
values are stored, and full of the machinery's own words (installers, pins, BCP 47 tags, terminal
commands). It is now organised by what a person is looking for — **You, Workspace, Connections, This
device** — and nearly everything in it can be changed by hand, without asking an agent. Every value
says where it applies (everywhere, one persona, this device, or one kind of app), so one list of
settings can sync between devices and each device still knows which settings are its own.

**Status:** Sean, 2026-10-27: "a user should be able to manually change as much of the workspace as
possible through user controls, proper user flows, progressive disclosure". Built on branch
`claude/synapse-settings-redesign-cbbee6`. Decisions [D149](decisions.md#d149)–[D153](decisions.md#d153)
are proposed.

---

## 1. What was wrong (the evaluation)

A walk through the app as someone who just installed it, not as its builders.

| # | Where | What a person met | Why it fails them | Now |
|---|---|---|---|---|
| E1 | Rail, profile menu, page header | Settings three ways: a rail row, a profile menu item, and an Appearance menu in every page header that repeated Settings → Appearance | Three doors to one room make people wonder if they're different rooms | One door: the profile menu, and ⌘, as in every Mac app. Appearance lives in Settings and the palette |
| E2 | Every page header | A "Personal" badge that looked like a control and wasn't | It named a persona but couldn't change it, and stayed "Personal" on employer work | Gone. The persona in focus is in the profile row, with its colour, and switches there |
| E3 | Rail foot | The open workspace as a folder name under Settings, with no way to switch | The workspace is the biggest context there is, and it was the smallest thing on screen | A workspace switcher at the top of the rail, where Slack, Linear and Notion keep theirs |
| E4 | Profile menu | "No account: your devices are who you are" and nothing to edit | An explanation where a person expects their profile | Profile page: name, email, persona focus |
| E5 | Settings → General | A free-text field for "a language tag, such as en-GB" | Asks for a standard's syntax; one value had to carry language, formats and place together | Region & language (§4) |
| E6 | Settings → Personas & access | Read-only tables of identities and owner rules, a "Read-only" badge, and terminal commands to copy | The person can see the problem and can't act on it; D147 had already said no person should be sent to a terminal | Personas and Accounts & repos are things to manage; the diagnostics sit behind a disclosure |
| E7 | Settings → Workspace setup | Installer script names, a pinned commit SHA against `main`, "the scheduled doctor" | Back-of-house machinery as the front page | Upkeep (§5): a status, a Check now, a schedule; the machinery one disclosure down |
| E8 | Settings nav | Three of eight sections were "comes with Stage N" placeholders | A settings area that is mostly empty reads as unfinished | Agents folded into Agent apps; two placeholders remain, with what they'll hold |
| E9 | Settings pages | No titles or purpose lines; sections differed in layout | Each page had to be learned on its own | One page pattern: title, one sentence, groups of rows; each row's control and scope on the right |
| E10 | Region, theme | Device-only storage (`settings.json`, `localStorage`) | Nothing could follow you to another device, and nothing could differ by persona | Preferences with a scope (§3) |

Not changed here, noted for later passes: Agent apps opens on a numeric hero ("1 of 2 apps found
here") and a "Check local model ports" action whose words only an engineer reads; it should be a grid
of apps with a Connect button each, like Accounts. The Sample badge takes a line at the top of every
settings page. Unicron sizes a menu to the button that opens it, which forces one width override for
the small scope chip (a width prop upstream would remove it).

## 2. The shape

| Group | Section | What a person does there |
|---|---|---|
| **You** | Profile | Name, email, the persona this device is focused on |
| | Personas | Add, edit and remove personas: name, kind, commit name and email, how agents publish (branch and review, or direct), colour |
| | Region & language | §4 |
| | Appearance | Theme, motion |
| | Notifications | Which events tap you, quiet hours |
| **Workspace** | Workspaces | Open, assign to a persona, add (create or import), forget |
| | Rules & instructions | The Markdown every agent reads, grouped by who reads it, each one click from the editor |
| | Upkeep | §5 |
| **Connections** | Accounts & repos | §6 |
| | Integrations | MCP servers, CLIs, APIs (Stage 4) |
| | Agent apps | As before |
| | Plugins | Stage 5 |
| **This device** | Device & security | Start at login, lock |

A search box above the sections finds them by name or by what's in them ("currency", "github",
"touch id"); the command palette searches the same words.

Progressive disclosure is one rule: the everyday control is on the page; the detail most people
never need ("how upkeep works", "what this device holds", "for agents and files") is one disclosure
down, never deleted.

## 3. One list of preferences, each with a scope (D149)

Sean, 2026-10-27, preferred "a unified control schema that is stored regardless of persona or user
profile … so that when Synapse apps sync between each other across devices, each device and surface
knows which one it is and what settings pertinent to it."

- **An entry** is `{key, scope, value, device, at}`. Keys are dotted words (`region.hour_cycle`).
  The scope is one of `everywhere`, `persona:<id>`, `device:<id>` or `surface:<desktop|tray|cli|web|mobile>`.
- **Reading:** a device picks, for each key, the most specific entry that matches it:
  **device → surface → persona in focus → everywhere → default**. No setting is copied per persona;
  a persona is one more scope.
- **Writing:** a change goes to the scope its value already comes from, so a device's own choice
  stays on the device. Each row's scope chip moves it ("Only on this device", "Only for Acme", "Only
  in the desktop app") and lists other places that set it differently, each with a reset, so nothing
  is hidden.
- **Some settings take only some scopes.** Start at login is device-only; persona focus is device or
  surface; your name is everywhere.
- **Built:** the service keeps the list (`prefs`, `set_pref`; `crates/sy-service/src/prefs.rs`) under
  `prefs` in the app's `settings.json`; the app resolves it (`app/src/lib/prefs.ts`). Theme, region,
  notifications, name and persona focus use it now.
- **Where it syncs (Sean, 2026-10-27):** through the app's own sync, which arrives when devices
  link (Stage 6). A **backup in the workspace** is optional, a switch on Profile → Sync and backup.
  It lives at `.sy/preferences.json` and lets a workspace imported from an old account bring its
  preferences back.
- **The backup is idempotent.** Each time a sync starts (until Stage 6, when the app opens and after
  each change) the service writes the list sorted, in one layout, with no clock of its own. An
  unchanged list leaves the file byte for byte as it was, so git sees no change.
- **A workspace that brings preferences the app lacks asks once.** When a workspace's backup holds
  entries this app doesn't have, or holds differently, and no choice is recorded for that workspace,
  the app asks: **use the workspace's** (take the backup whole), **combine** (add what the app lacks,
  keep the app's own values where they differ), or **keep this app's**. The choice is remembered per
  workspace, applied, and the backup refreshed to match. Profile → Sync and backup shows the choice
  and offers "Restore what's missing" later.
- **Built:** `prefs.rs` (`canonical`, `write_backup`, `sync_started`, `status`, `choose`), the
  service's `prefs_backup_status`, `prefs_backup_now` and `prefs_choose`, and the app's
  `PrefsBackup.tsx`.

## 4. Region & language (D152)

Four separate ideas, because people's lives separate them:

1. **Language:** what names of days and months read in.
2. **Formats:** whose conventions dates, numbers, money and units follow. Defaults to the
   language's region; each part (clock, first day, units, currency) can be changed alone.
3. **Where you are:** the time zone.
4. **Other regions:** places you work with; their time and money show beside yours, written your way.

"I'm in …" fills in formats, currency, units and time zone from one choice and keeps your language.
A live preview shows a date, time, number and amount as you change things.

- A US citizen on a UK work visa: US English, US formats, London's clock.
- A German working in Kyiv: German, German formats, Kyiv's clock, hryvnia beside euros.

Files never change: dates stay `YYYY-MM-DD`, numbers plain decimal. The engine's `set_region` still
receives one tag (language with the formats region) so its own values match.

## 5. Upkeep: the machinery goes back of house (D151)

By installing Synapse, the person asked for the workspace to be kept set up. Like a disk cleaner's
"Scan", upkeep is a sweep you can start (**Check now**) and a schedule that runs it with no window
open. The page shows one status ("All set up", or "1 change waits for you"), the changes waiting for
a person in plain words with a Review button, and three controls: keep this device set up, how often,
and fix what's safe without asking. D147's walls are unchanged: only installers the workspace marks
`backed-up` run unasked; anything touching identities, credentials, hooks or agent permissions always
waits for a click. Installer names, the pin and the doctor's report remain, one disclosure down.

## 6. Accounts & repos: integrations with instances (D153)

A Git provider is an integration with as many instances as you have accounts: two GitHub logins, a
GitLab, a company's own GitHub Enterprise, a self-hosted server. Each account:

- **works for one persona**, so an agent on one side never reaches the other's repos;
- **reaches owners** (orgs and users) whose repos use it;
- **signs in on the provider's own page**, with the token kept in the system keychain and never shown
  (the Broker, D110, does the real sign-in in Stage 4).

Accounts are listed by provider with "Another GitHub account"; providers with no account yet sit in a
"Connect another provider" grid. Accounts with no persona are called out, since no agent will use them.

## 7. What is real and what is sample

| Part | In the app today | In a browser (sample) |
|---|---|---|
| Preferences (theme, region, notifications, name, persona focus) | Real: the service's `prefs` | In memory |
| Rule files | Real: the Library's editor, autosave and merge | Sample files |
| Device (start at login) | Real | In memory |
| Personas, accounts, workspaces | Read from the workspace's tables (`access`); a change says it comes with Stage 4 and changes nothing | Every flow works, in memory |
| Upkeep's status, schedule and sweep | Says it comes with Stage 4; the D147 approvals below it are real | Works, in memory |

The writes for personas, accounts and workspaces need the workspace's tables to take changes from
the app (`devices.json`, `context-remotes.json`), which is Stage 4's access process.
