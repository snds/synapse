# SP5: do agent apps' shells pick up the shim?

**Question (Stage 4, item 2):** when an agent app runs a command, which shell startup files has its shell read? Item 11 has to put the `gh` shim's folder first on PATH somewhere every agent shell reads, including non-interactive ones, and `sy run` relies on exported variables reaching the command.

**How:** `sp5.sh setup` adds a marked block to each of `.zshenv`, `.zprofile`, `.zshrc`, `.bash_profile`, `.bashrc` and `.profile`, after backing each up. Each block puts its own stand-in `gh` first on PATH and exports its own marker. Each agent app then runs `sp5.sh probe <app>`, which records which markers it sees, which `gh` comes first, which shell ran it and what started that shell. `sp5.sh teardown` puts every file back byte for byte. Nothing reads or prints a token.

**In this container (bash only, 2026-11-04):** a plain `bash -c` reads no startup file, so the real `gh` comes first; a login shell reads `.bash_profile`; an interactive one reads `.bashrc`. zsh, which macOS uses, reads `.zshenv` in every case, so `.zshenv` is the likely home for the shim's PATH line. The Mac is what decides it.

**Still to run, on the Personal MBP:** Claude Code in Terminal, the Claude desktop app, Cursor's agent and Codex.

```bash
cd /Users/snds/Projects/synapse/spikes && sp5-shells/sp5.sh setup
# in each app, ask its agent: run ~/.local/share/sy-sp5/sp5.sh probe "<app name>"
~/.local/share/sy-sp5/sp5.sh report
~/.local/share/sy-sp5/sp5.sh teardown
```
