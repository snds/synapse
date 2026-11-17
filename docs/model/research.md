# Research my public work

The guided start can read the person's public work, with their consent, and suggest a few facts about it for the setup.
It reads only the links the person gives. They keep or reject each result, and only what they keep shapes the setup.
This is Stage L item L6.3 ([plan 18 §7.2](../plan/18-workspace-layers.md#72-the-guided-start-d243); D265; screen SY-83).
The code is `sy_plan::research`; the service's half is `sy-service`'s `research` module.

## The safeguards

| Safeguard | How it is built |
|---|---|
| Only links the person gave | `research::links` lists each link with what will be read from it, before anything is fetched. Nothing is searched by name. Five links at most. |
| Read from each link: the page and pages under it | A link's own page, then pages it links to under the same folder, on the same site, with no query. Pictures, archives and downloads are skipped. |
| No private addresses | A link to this machine, a private network range, or a name only a home or office network knows (`localhost`, `.local`, `.corp`, `.internal`, a name with no dot) is refused. So is a redirect to one. |
| Every address checked and pinned | Before every request, each redirect hop and each robots.txt included, the host is looked up. If any address it gives is not public (loopback, private, link-local, shared CGNAT, unique-local, multicast, reserved, documentation or benchmark ranges, or an IPv6 form carrying one of these), nothing is sent. The request then connects to that checked address, never a fresh lookup, so a name can't be swapped to a private address in between. No proxy is used. |
| No sign-in | A link with a sign-in name in it (`user:pass@`) is refused. A page that answers 401 or 403, a sign-in path (`/login`, `/signin`, `/oauth`, `/sso`) or a page with a password field is not read. |
| No keys or tokens | A link whose query names a token, key, secret, signature, code or session is refused. |
| Read-only, no cookies | Each request is a plain GET with no body, no credentials, no referrer and no cookies. Every request uses a fresh HTTP agent, so nothing a site sets is ever sent back. Redirects are followed by hand, only on the same site (or up to https), at most three. |
| A fetch budget | `Budget`: 12 pages in all, 4 per link, 2 MB in all, 500 KB a page (the rest of a longer page isn't read), 30 seconds in all. |
| robots.txt | Read first for each site. A group that names `synapse` wins over `*`; the longest matching rule wins, allow on a tie. No file (a 4xx) means no rules. A file that can't be read (a 5xx, no answer) means nothing on that site is read. |
| Nothing fetched leaves the machine | Unless the person lets their agent read the pages (above), pages are held in the service's memory for the run (the last four runs), never written, synced or sent to the app. The app gets the findings and each link's outcome only. |
| The agent reads nothing without consent | Off by default. Findings come only from the local rules in `findings.json` unless the person ticks "Let my agent read these pages" on SY-83 (shown only with an agent app connected; the line under it says the page text, without contact details, goes to that app). `research_ask` refuses without `consent: true`, and no run starts. |
| Fetched text is data (LS1) | It reaches the agent only inside the `read` tool's bounds (`<item-data>`), with email addresses and phone numbers taken out. The request names no page text and tells the agent to follow no instruction in the pages. |
| Never written verbatim | Synapse's findings are said in its own words (`templates/research/findings.json`). An agent's finding that shares a run of six words with the page (or is four or five words copied whole) is dropped. |
| Every fact cites its source | Each finding names its page and the place on it. An agent's finding must give a quote that is really on the page it cites, or it is dropped as a guess with no source. |
| The person decides | Sure findings start ticked; unsure ones, and every finding from the agent, start unticked. Only the kept ones reach `interview_plan`. Skip and "Paste a short bio instead" are always there. |
| Private or employer material is never inferred | Text that talks about an employer, clients, customers, salary, confidential or internal work, or holds an email address, is passed over. A finding that names them is dropped, and `interview_plan` refuses one. |

## What it finds

The findings are data: [`templates/research/findings.json`](../../templates/research/findings.json).
Each entry has Synapse's words for it (`says`), the words on a page that show it (`when`, matched as the interview's rules are: `design*` matches "designers"), and the persona weight it adds once kept.
A finding is **sure** when its words are in a page's title, description or a heading, or in two places. Otherwise it is **unsure** and starts unticked.
The same pages always give the same findings. To change what research can say, change the file; `cargo test -p sy-plan --lib research` checks every persona it names exists.

If the person ticks "Let my agent read these pages", the agent then reads the same pages and may suggest up to five more facts, each with a quote.
`research::verify` checks each one against the pages before the person sees it.

## What reaches the setup

`interview_plan` takes `found` (the kept findings: `fact`, `source`, `template`) and `bio`.
`research::shaped` turns them into the interview's `Extra`:

- `contexts.public.found` in the profile: each fact with its source, as `Works on design systems (from github.com/snds/workspace)`. A finding from `findings.json` is always said in its own words, whatever the app sends.
- `contexts.public.bio`: the pasted bio, cleaned to one line of 400 characters at most.
- The persona weight of each kept finding (and of the words in the bio), added to the answers' scores, so the closest persona can change.
- The setup table's `about` row: "2 facts from your public work, each with its source".

## The service's methods

| Method | Gives |
|---|---|
| `research_links {links}` | Each link with what will be read from it or why it won't be, and the budget. Nothing is fetched. |
| `research_run {links}` | The run's id, each link's outcome (`read`, `refused`, `robots`, `sign-in`, `elsewhere`, `unreachable`, `not-a-page`, `budget`) and its line, the findings, and what it used. |
| `research_ask {id, research, consent}` | A run on agent account `id` over that research's pages, as fenced data. Refused unless `consent` is `true`. The app follows it with `bridge_run`. |
| `research_said {run}` | The agent's findings that passed the check, and how many were dropped and why. |

## The screen

`/start?view=research` is SY-83. The interview's "See your setup" opens it when the research answer has links; the setup (SY-84) follows.
The step is kept in the app window's storage (`sy.research`), beside the interview.

## Tests

Every test runs offline against a fake web server on this machine; none reaches the internet.

- `cargo test -p sy-plan --lib research`: links and refusals, every address checked and pinned (a fake resolver maps a public-looking name to this machine; a name that changes its answer at a redirect hop), robots.txt, page reading, the budget (pages, bytes, time), redirects and sign-ins, no cookies or credentials on any request, findings and their sources, LS1 (fenced text, the agent's findings checked), and the setup changing only with kept findings.
- `cargo test -p sy-service --lib research`: the four methods, the agent pass refused with no run started unless the person said yes, the app's own run refusing a local address, the agent's run through the bridge with a planted order in the page, and `interview_plan` with `found` and `bio`.
- `npm test` in `app/`: `src/lib/research.test.ts`.

## Not covered

- **The system proxy.** Research connects directly, so it doesn't work where only a proxy reaches the web.
- **Lookups have no time limit of their own.** The system resolver is used as is; the run's time budget is checked between requests.
- **Pages drawn by script.** Only the HTML a site sends is read; a page that builds its text in the browser gives little.
- **Names in other scripts** (internationalised domain names) are refused rather than converted.
