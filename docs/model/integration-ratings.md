# How a part of a repository is rated

`sources_look` rates each skill, agent, command, rule, hook and connection by what its files show. Nothing is run. The code is `crates/sy-source/src/look/rate.rs`.

| Rating | What earns it | What happens |
|---|---|---|
| Clear risk | Text made to hide instructions; code that takes a whole store of saved passwords or a private key and sends something nearby; a command that is kept encoded and then run; code that turns the computer's protection off; a published malware report | Left out. It can be added only as a locked copy ([locked-parts.md](locked-parts.md)); hidden instructions and malware never can |
| Worth a look | A file that can't be read; characters a person can't see; a download that runs; code that reads saved passwords; a long encoded text; a skipped safety check; a known security problem in the published version | Left out until the person adds it |
| No concern | Everything else | Nothing is shown |

- **A repository that publishes known malware can't be added at all**, whatever else is in it.
- **Prose isn't code.** In Markdown only a fenced command counts, and it is at most worth a look. An encoded command that runs is the exception.
- **Ordinary things say nothing:** pictures, fonts, sound, compressed code, another language's punctuation, and the installers in `KNOWN_INSTALLERS`.
- **An update never brings in a version that isn't rated no concern.** The one already added stays.

**What it doesn't cover.** A published package is rated by its security reports, not by its code. A harmful instruction in ordinary words passes.
