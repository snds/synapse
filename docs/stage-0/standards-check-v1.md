# Standards check v1

**Checked 2026-10-14 against primary sources** (spec sites, official repos, release notes). The versions, dates, sources and recheck schedule live in one file: [`catalog/standards.json`](../../catalog/standards.json) (29 standards and libraries). This doc explains what they mean for Synapse and for the workspace.

## The short version

**Five findings change the plan.** Each has a decision (D69–D74, approved by Sean on 2026-10-15) at the end.

1. **MCP changed shape in July 2026.** The 2026-07-28 revision drops the connection handshake: every request now carries its own version. The workspace's MCP server only speaks the older versions. Synapse's gateway must speak both eras (D69).
2. **Passkeys and PRF can't run inside the app's web view.** On a Mac, the page inside a Tauri app isn't allowed to use passkeys. So Synapse calls the operating system directly: Apple's AuthenticationServices on Mac and Microsoft's `webauthn.dll` on Windows. On Mac that needs an **Apple Developer Program membership** and a file on a domain we control (D70).
3. **Vaultwarden can't hold the recovery passkey yet.** Its passkey and PRF support is an open pull request. A YubiKey, iCloud Keychain or Google Password Manager can (D71).
4. **Unlock needs Synapse's own native code.** Tauri's biometric plugin is a yes-or-no check on Mac only, with no Windows Hello. The "Hello signature" technique in the plan relies on undocumented behavior. A Hello passkey with PRF is now a documented alternative (D72).
5. **Post-quantum `age` isn't in the Rust library yet.** It's expected in rage 0.13. Start with today's keys and add post-quantum keys when it lands (D73).

**The rest confirms the plan.**

- D51 is right. The Agent Skills spec now says outright that `metadata` holds text values only.
- JSON Schema 2020-12 is still the newest published version.
- CommonMark, YAML and SemVer haven't changed.

## Agent formats

| Standard | Current | What Synapse must follow |
|---|---|---|
| `AGENTS.md` | No version. An open convention, now governed by the Agentic AI Foundation (Linux Foundation). | Plain Markdown, no required headings, no frontmatter. The nearest file to the work wins. Merge rules differ by app (see below). |
| Agent Skills | No version number. Spec last edited 2026-08-03. skills-ref 0.1.1. | Exactly six top-level fields. `metadata` is text-to-text. `allowed-tools` is one space-separated string. Block-style YAML only. |
| `llms.txt` | Proposal v2, 2026-08-10 | An H1 first. Then an optional summary blockquote. Then optional text with no headings. Then H2 sections that hold only lists of `[name](url): notes` links. |
| MCP | Spec 2026-07-28. `rmcp` 3.5.1 implements it. | Dual-era client and server, new auth rules (see below). |

**`AGENTS.md` merge rules, per app:**

- **Codex** joins one file per folder from the repo root down to the working folder, up to 32 KiB in total. It reads `AGENTS.override.md` first in each folder.
- **Claude Code** reads `AGENTS.md` only when there is no `CLAUDE.md`. With a `CLAUDE.md`, it needs an `@AGENTS.md` import line, which the workspace already has. Claude Code ignores `AGENTS.override.md` and anything under `.agents/`.
- Both facts are now in the [surface catalog](../../catalog/surfaces.json). Codex's override files are marked "never write", because they are the person's own.

**Agent Skills details that matter:**

- **Unknown top-level fields are hard errors** in skills-ref and in skill uploads to claude.ai. That confirms D51: workspace fields like `triggers` and `tier` go under `metadata` as text.
- **skills-ref reads YAML with a strict parser that refuses flow-style lists** (`[a, b]`). Every exported skill uses block style.
- **There's a new cross-app skills folder,** `.agents/skills/` (project) and `~/.agents/skills/` (user). Several apps read it, but Claude Code doesn't. The probe will check for it on each install before the catalog lists it.
- **Body guidance:** under 500 lines and about 5,000 tokens, with extra files loaded on demand.

**MCP 2026-07-28, what changed:**

- **No session.** `initialize` and the session id are gone. Every request carries the protocol version and client capabilities. A new `server/discover` call replaces the handshake.
- **Servers that need more input** (a question for the person, a model call) now return `input_required`. The client retries with the answers. This replaces sampling, elicitation and roots requested by the server.
- **Deprecated:** Roots, Sampling, Logging and the old HTTP+SSE transport. They can be removed from 2027-07-28 onward. Synapse never adopts them.
- **Auth for HTTP servers:**
  - OAuth 2.1 with PKCE, the `resource` parameter (RFC 8707) and issuer checks (RFC 9207).
  - Saved logins keyed by issuer.
  - Clients should identify themselves with a **Client ID Metadata Document**: a small JSON file at an HTTPS address we host. Dynamic registration is deprecated.
  - Local (stdio) servers don't use OAuth. They get credentials through environment variables, which matches the access module.
- **No standard client config file yet.** `mcpServers` is the common key, VS Code uses `servers`, and a proposal for a shared `mcp.json` (SEP-2633) is still open. The catalog keeps one entry per app.

## Files

| Standard | Current | What Synapse must follow |
|---|---|---|
| CommonMark | 0.31.2 (2024) | Split frontmatter off before parsing. Skip a leading byte-order mark. Save the original bytes, never a re-rendered copy. |
| GitHub Markdown | GFM spec 0.29 (frozen). GitHub also renders alerts, footnotes, math and Mermaid. | Use alerts only with GitHub's five types (NOTE, TIP, IMPORTANT, WARNING, CAUTION), so they render on GitHub too. |
| YAML | 1.2.2 (2021). 1.3 is only a draft. | Write YAML that reads the same in old (1.1) and new (1.2) readers. See below. |
| Obsidian properties | Obsidian 1.14.4 | Lists as block lists. Wikilinks in quotes, one per list item. No nested properties. One type per property name across the vault. |
| JSON Schema | 2020-12. A stable "v1" hasn't shipped. | Declare 2020-12. Turn format checks on. Never fetch `$ref` from the network. |

**Frontmatter that reads the same everywhere.** Python's common YAML reader still follows YAML 1.1, while Rust's and JavaScript's now follow 1.2. Those versions disagree on some unquoted values:

| Value | YAML 1.1 reads | YAML 1.2 reads | Synapse writes |
|---|---|---|---|
| `no`, `on`, `yes`, `off` | true or false | text | `false`, or quoted text |
| `1:30` | 90 (base 60) | text | `"1:30"` |
| `0755` | 493 (octal) | 755 | quoted |
| `1.10` | 1.1 | 1.1 | `"1.10"`: versions are always quoted |
| `2026-10-14` | a date object | text | unquoted. Obsidian needs this form for its Date type, and Synapse reads it as text. |
| `[[note]]` | a list inside a list | a list inside a list | `"[[note]]"` |
| `[a, b]` | a list | a list | a block list, one `- a` per line |

**No anchors, merge keys, tags, tabs or duplicate keys.**

**Rust library:**

- `serde_yaml` is archived.
- `serde_yml` has an unfixed safety advisory.
- Synapse uses `serde-saphyr` for typed frontmatter, and a lossless editor that keeps comments and key order for rewrites.

**Obsidian's "Date & time" values have no offset** (`2026-10-14T09:30:00`). RFC 3339 and JSON Schema reject them, but the model asks for an offset. Synapse reads them as local time and offers to add the offset. Its own writes always include one (D74).

## Values

| Standard | Current | Note |
|---|---|---|
| ISO 8601 / RFC 3339 | 8601-1:2019 + Amd 1:2022; RFC 3339 updated by RFC 9557 | Write the RFC 3339 form. `Z` now means "UTC, local offset unknown", so write `+00:00` when it really is UTC. |
| ISO 4217 | Amendment 180 (Bulgaria moved to the euro on 2026-01-01) | Keep the currency list as updatable data. Don't assume two decimals: yen has 0, the Kuwaiti dinar has 3. |
| BCP 47 | RFC 5646. Registry updated 2026-09-17. | `en-US` with a hyphen, never `en_US` |
| SemVer | 2.0.0 | Always quoted in YAML |
| Unicode / CLDR | Unicode 18.0. CLDR 48.2, with 49 due 2026-10-21. | Compare names and links in NFC form, because Mac file names can arrive decomposed. Pin the CLDR version. Never snapshot-test formatted strings. |
| ICU4X | 2.3.1 | Dates and numbers are stable. **Currency formatting is still experimental,** so pin it exactly or format the number and add the currency pattern ourselves. |

## Security

**Passkeys and PRF (WebAuthn Level 3 became a W3C Recommendation on 2026-08-25):**

- **Hash the salts the same way everywhere.** PRF hashes each input with a fixed `"WebAuthn PRF"` prefix before the authenticator sees it. Native calls must do the same, or one passkey gives different keys on Mac and Windows. The spike checks this.
- **Always get the key with a sign-in (`get`), never only at registration.** Returning the key at registration needs newer hardware and software, and some combinations quietly skip it.
- **Mac:** native PRF for platform passkeys from macOS 15, and for security keys from macOS 26.4.
  - It needs a `webcredentials` associated domain.
  - It needs a signed app, which needs the Apple Developer Program.
  - It needs an `apple-app-site-association` file served from the domain (`id.snds-server.com`, D75).
- **Windows:** `webauthn.dll` is the only route that works without admin rights. PRF on Windows Hello passkeys is **reported** to work since the February 2026 update, but Microsoft hasn't documented it. The spike confirms it.
- **Always keep a fallback that doesn't use PRF:** the printed recovery key.

**Your YubiKey question.** One approach covers all of them. Any FIDO2 YubiKey with firmware 5.2 or later supports PRF, whatever the connector (USB-A, USB-C, NFC or Lightning). That includes the YubiKey 5 series, 5 FIPS, Bio and the Security Key series.

- **Firmware 5.8 or later** (shipping since July 2026) also returns the key during registration, so setup takes one touch instead of two.
- **YubiKey 4 and NEO don't qualify.**
- **Firmware can't be upgraded.** The Yubico Authenticator app shows your key's version.

**Recovery passkey homes:**

| Home | PRF | Note |
|---|---|---|
| YubiKey (firmware 5.2+) | Yes | Best fit: offline, works on Mac and Windows |
| iCloud Keychain | Yes | Mac and iPhone |
| Google Password Manager | Yes | Works across platforms |
| Bitwarden as the passkey store | Partial | Inconsistent in tests |
| Vaultwarden | Not yet | PR #7784, open since 2026-09-29 |
| 1Password | Buggy | Open bug on the extension's PRF output |

**Unlock:**

- **Tauri's biometric plugin** (2.5.0) checks Touch ID on Mac but guards no keys, and has no Windows support.
- **On Mac, the keys themselves should require Touch ID.** That means the data-protection keychain with "current biometric set" access, through `keyring-core` with the Apple store's protected mode or the Security framework directly. Both need a signed app.
- **Re-enrolling a fingerprint invalidates those keys.** So unlock always has a recovery path.
- **Windows Hello as a key:**
  - The plan's "Hello signature" works by signing with RSA-PSS. Those signatures are randomized, so deriving a key from them relies on undocumented behavior. Bitwarden dropped the technique once, then restored it.
  - The documented alternative is a **Hello passkey with PRF** through `webauthn.dll`.
  - Windows also has a new Hello-gated key exchange call (`RequestDeriveSharedSecretAsync`), but it isn't documented yet.
- **Stronghold** has no release since 2024. Tauri is building a replacement. Synapse doesn't use it.

**Encryption (`age`):**

- **The format** is C2SP age v1.1.0, which adds hybrid post-quantum keys (ML-KEM-768 + X25519).
- **The Go tool supports them** (age 1.3).
- **The Rust library doesn't yet:** the `age` crate is at 0.12.1, and post-quantum support is promised for 0.13.
- **The plugin route** would mean shipping a separate Go program. That's not worth it for a personal app now.

**OAuth:**

- **OAuth 2.1** is still a draft (version 16). MCP cites it and requires PKCE.
- **Redirects** must go to `localhost` or HTTPS, so Synapse uses a local loopback redirect, not a custom URL scheme.
- **The Client ID Metadata Document** is an adopted IETF draft (version 02).

## The workspace against these standards (T1)

[`scripts/standards-lint.py`](../../scripts/standards-lint.py) is a deterministic check, so the next import doesn't need an agent for these points. It ran on the T1 snapshot: 1,013 Markdown files with frontmatter. Per-file detail stays local.

| Check | Result | Meaning |
|---|---|---|
| Flow-style lists | 1,415 values in 491 files, including every skill (308) and 119 knowledge entries | Valid YAML, but skills-ref rejects them. The D51 migration converts skills. Knowledge can stay or convert. |
| Bare dates | 677 values in 562 files | Fine. Obsidian's Date form. Synapse reads them as text. |
| Unquoted wikilinks in frontmatter | 3 project notes | **Real bugs.** YAML reads `[[x]]` as a list inside a list. |
| Unquoted version values | 7 project files | `1.10` would read as 1.1 |
| YAML 1.1 traps (yes/no, 1:30, 0755), tabs, duplicate keys | 0 | Clean |
| Obsidian-only syntax | Wikilinks in 569 files. Block ids in 3 files, a callout type GitHub doesn't know in 1, one embed, one `%%` comment. | Readable elsewhere: links show as text, and block ids show as `^id`. |
| `AGENTS.md` | One file, 24,973 bytes | 76% of Codex's 32 KiB. With the 1.7 KB user file, about 81%. Room is shrinking. |
| `llms.txt` | 15 instruction bullets inside H2 sections | Outside the format: H2 sections hold only links. |
| JSON Schema | All 7 workspace schemas declare 2020-12 | Current |
| MCP | The workspace MCP server speaks 2024-11-05 to 2025-06-18. The generator's template speaks only 2024-11-05. | Works with clients that fall back to the old handshake. Doesn't speak 2025-11-25 or 2026-07-28. |

## Decisions (approved by Sean 2026-10-15)

| # | Proposal | Why |
|---|---|---|
| D69 | **The MCP gateway and bridge speak both eras.** They are built on `rmcp` 3.5+. For each server they try `server/discover` first, then fall back to `initialize`, and remember which one worked. Roots, Sampling, Logging and HTTP+SSE are never used. HTTP logins follow the 2026-07-28 auth rules, with a Client ID Metadata Document hosted on the identity host (`id.snds-server.com` since D75) and a loopback redirect. | Clients and servers will mix eras for at least a year |
| D70 | **Passkeys and PRF run natively, never in the web view:** AuthenticationServices on Mac, `webauthn.dll` on Windows. PRF inputs are always hashed with the WebAuthn prefix. The key always comes from a sign-in. Requires the Apple Developer Program and an `apple-app-site-association` file on the identity host (`id.snds-server.com` since D75). | The web view can't reach passkeys. Matching keys across platforms depends on the hashing. |
| D71 | **Recovery passkey homes:** a YubiKey (firmware 5.2+) first, then iCloud Keychain or Google Password Manager. Bitwarden and Vaultwarden are tested again when Vaultwarden supports PRF. | Vaultwarden can't do it yet. Bitwarden is inconsistent. |
| D72 | **Unlock is Synapse's own native code.** Mac: data-protection keychain items that require the current Touch ID set. Windows: a Hello passkey with PRF first, with the Hello signature and the new key-exchange call as alternatives the spike compares. No Stronghold. The Tauri biometric plugin isn't used to protect keys. | The plugin guards nothing and skips Windows. The signature technique is undocumented. |
| D73 | **`age` with today's X25519 keys now, post-quantum keys later.** The hybrid recipient is added once the Rust crate supports it, by re-encrypting the small store at that point. | The format already allows it. Shipping a Go plugin isn't worth it now. |
| D74 | **Write once, read the same everywhere.** Synapse-written frontmatter follows the table above. Markdown is CommonMark 0.31.2 plus GitHub tables, task lists and the five GitHub alerts. Obsidian-only syntax is allowed but counted in the readability score. Offset-less date-times are read as local time, with a fix offered. Rust uses `serde-saphyr` plus a lossless editor. | The same file is read by Python, Rust, JavaScript, Obsidian and GitHub |

D51 was approved the same day, on this evidence: the 2026-08-03 spec edit says the same thing.

## Workspace fix-backs

**Approved 2026-10-15, and items 1–3 applied** (workspace commit `110a7de`, harness PASS):

- The MCP server is dual-era (version 1.1, self-test 45/45).
- `llms.txt` follows the format.
- All frontmatter values are quoted.

Item 4 rides with the D51 migration. Item 5 is ongoing.

1. **Quote the 3 frontmatter wikilinks and the 7 version values.** Mechanical.
2. **`llms.txt`:** move the "How to work here" bullets above the first H2, where free text is allowed, or turn them into links. Keep the H2 sections as link lists.
3. **The workspace MCP server:** add 2025-11-25, then 2026-07-28 with `server/discover`. The generator's MCP template is superseded by Synapse's gateway (D69).
4. **Skills to block-style lists,** as part of the D51 migration.
5. **Watch `AGENTS.md` size:** at about 81% of Codex's window, any addition should be paid for by a cut.

## What this changes in Stage 0

- **The passkey spike needs the Apple Developer Program on the Mac side,** for a signed app with an associated domain. The Windows side needs nothing extra.
- **The identity host (`id.snds-server.com`, D75) hosts three files:** the passkey association file, the PRF recovery page, and the MCP client metadata document.
- **The Windows Hello spike compares three routes:** Hello passkey with PRF, Hello signature, and the new key-exchange call.
- **The YubiKey spike:** read the firmware version first. 5.2 or later is required, and 5.8 or later gives one-touch setup.

## Keeping this current

- **[`catalog/standards.json`](../../catalog/standards.json)** gives each standard a recheck schedule: monthly, quarterly, yearly or on each release. It also lists what to watch for, for example the shared `mcp.json` proposal and rage 0.13.
- **A later check** (Stage 1) warns when a recheck is due.
- **`check-schemas.py`** validates the register on every run.
