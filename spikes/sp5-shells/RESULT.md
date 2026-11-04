# SP5: do agent apps' shells pick up the shim?

**Question (Stage 4, item 2):** when an agent app runs a command, which shell startup files has its shell read? Item 11 has to put the `gh` shim's folder first on PATH somewhere every agent shell reads, including non-interactive ones, and `sy run` relies on exported variables reaching the command.

**How:** `sp5.sh setup` adds a marked block to each of `.zshenv`, `.zprofile`, `.zshrc`, `.bash_profile`, `.bashrc` and `.profile`, after backing each up. Each block puts its own stand-in `gh` first on PATH and exports its own marker. Each agent app then runs `sp5.sh probe <app>`, which records which markers it sees, which `gh` comes first, which shell ran it and what started that shell. `sp5.sh teardown` puts every file back byte for byte. Nothing reads or prints a token.

**In this container (bash only, 2026-11-04):** a plain `bash -c` reads no startup file, so the real `gh` comes first; a login shell reads `.bash_profile`; an interactive one reads `.bashrc`. zsh, which macOS uses, reads `.zshenv` in every case, so `.zshenv` is the likely home for the shim's PATH line. The Mac is what decides it.

**On the Personal MBP (2026-11-04), two apps:**

| App | Startup files its shell read | First `gh` on PATH |
|---|---|---|
| Codex | `.zshenv` | the stand-in from `.zshenv` |
| Claude Code in Terminal | `.zshenv`, `.zprofile`, `.zshrc` | the stand-in from `.zshrc` |

- **`.zshenv` is the only file both read.** Codex runs a non-interactive zsh, which skips the others, so the shim's PATH line must be there.
- **`.zshenv` alone loses in a login shell.** Claude Code's shell is a login shell: it reads `.zshenv` first, macOS's `/etc/zprofile` then reorders PATH (`path_helper`), and `.zprofile` and `.zshrc` prepend their own folders after it. Whatever runs last comes first, so Homebrew's real `gh` would beat a shim placed only in `.zshenv`.
- **So item 11 writes two marked lines:** the shim's folder first on PATH in `.zshenv`, and again at the end of `.zshrc`, moved to the front without a duplicate. `sy uninstall` removes both byte for byte.
- Inside Claude Code's sandbox `ps` couldn't name the shell or its parent (`?`); the markers and the first `gh` came through, which is what the question needs.

**Not run:** the Claude desktop app and Cursor's agent (Sean, 2026-11-04: record the two and move on). They can be added later with the same four steps.

```bash
cd /Users/snds/Projects/synapse/spikes && sp5-shells/sp5.sh setup
# in each app, ask its agent: run ~/.local/share/sy-sp5/sp5.sh probe "<app name>"
~/.local/share/sy-sp5/sp5.sh report
~/.local/share/sy-sp5/sp5.sh teardown
```
