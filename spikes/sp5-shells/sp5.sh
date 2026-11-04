#!/usr/bin/env bash
# SP5 (Stage 4): which shell startup files do agent apps' shells read, so Synapse knows where the
# `gh` shim's folder must go on PATH (item 11), and does an exported variable reach their commands?
#
#   sp5.sh setup     adds a marked block to each startup file, each putting its own stand-in `gh`
#                    first on PATH and exporting its own marker; backs every file up first
#   sp5.sh probe     what one shell sees; ask each agent app to run this (prints, and logs)
#   sp5.sh report    a table of every probe so far
#   sp5.sh teardown  puts every startup file back exactly as it was, and removes the spike's folder
#
# Nothing here reads or prints a token. The stand-in `gh` only prints which file put it on PATH.
set -euo pipefail
D="$HOME/.local/share/sy-sp5"
FILES=(.zshenv .zprofile .zshrc .bash_profile .bashrc .profile)
BEGIN="# >>> sy-sp5 (Synapse spike; remove with sp5.sh teardown) >>>"
END="# <<< sy-sp5 <<<"

setup() {
  [ -d "$D" ] && { echo "already set up ($D); run teardown first"; exit 1; }
  if grep -qF "$BEGIN" "${FILES[@]/#/$HOME/}" 2>/dev/null; then
    echo "a spike block is already in a startup file; remove it before setup" >&2; exit 1
  fi
  mkdir -p "$D/backup" "$D/log"
  date > "$D/set-up-at"
  cp "$0" "$D/sp5.sh"; chmod +x "$D/sp5.sh"
  for f in "${FILES[@]}"; do
    tag=${f#.}
    mkdir -p "$D/bin-$tag"
    printf '#!/bin/sh\necho "stand-in gh from %s"\n' "$f" > "$D/bin-$tag/gh"; chmod +x "$D/bin-$tag/gh"
    if [ -e "$HOME/$f" ]; then cp -p "$HOME/$f" "$D/backup/$f"; else : > "$D/backup/$f.absent"; fi
    printf '\n%s\nexport PATH="%s:$PATH"\nexport SY_SP5_%s=1\n%s\n' "$BEGIN" "$D/bin-$tag" "$(echo "$tag" | tr a-z A-Z | tr -c 'A-Z0-9\n' _)" "$END" >> "$HOME/$f"
  done
  echo "Set up. Now, in each app, ask its agent to run this one command and show you the output:"
  echo "  $D/sp5.sh probe <app name>"
  echo "Try: Claude Code (terminal), Claude Code (desktop app), Cursor's agent, Codex. Then: $D/sp5.sh report"
}

probe() {
  local app=${1:-unknown}
  local seen="" f tag var
  for f in "${FILES[@]}"; do
    tag=${f#.}; var="SY_SP5_$(echo "$tag" | tr a-z A-Z | tr -c 'A-Z0-9\n' _)"
    [ -n "${!var:-}" ] && seen="${seen:+$seen }$f"
  done
  local first; first=$(command -v gh >/dev/null 2>&1 && gh 2>/dev/null | head -1 || echo "no gh")
  case "$first" in "stand-in gh from "*) ;; *) first="real gh first ($(command -v gh || echo none))";; esac
  # The shell that ran this, and what started that shell (the agent app's process).
  local shell parent
  shell=$(ps -o comm= -p "$PPID" 2>/dev/null | sed 's#.*/##; s/^-//' || echo "?")
  parent=$(ps -o comm= -p "$(ps -o ppid= -p "$PPID" 2>/dev/null | tr -d ' ')" 2>/dev/null | sed 's#.*/##' || echo "?")
  local line; line=$(printf '%s\t%s\t%s\t%s\t%s' "$app" "${seen:-none}" "$first" "$shell" "$parent")
  echo "$line" | tee -a "$D/log/probes.tsv"
}

report() {
  [ -s "$D/log/probes.tsv" ] || { echo "no probes yet"; exit 0; }
  printf 'app\tstartup files read\tfirst gh on PATH\tshell\tstarted by\n'
  cat "$D/log/probes.tsv"
}

teardown() {
  [ -d "$D/backup" ] || { echo "nothing to tear down"; exit 0; }
  for f in "${FILES[@]}"; do
    if [ -e "$D/backup/$f.absent" ]; then rm -f "$HOME/$f"
    elif [ -e "$D/backup/$f" ]; then cp -p "$D/backup/$f" "$HOME/$f"; fi
  done
  [ -s "$D/log/probes.tsv" ] && cp "$D/log/probes.tsv" "$HOME/sy-sp5-probes.tsv" && echo "probes kept in ~/sy-sp5-probes.tsv"
  # Check, don't assume: a block still in any file means the restore didn't take.
  local left=""
  for f in "${FILES[@]}"; do grep -qF "$BEGIN" "$HOME/$f" 2>/dev/null && left="$left ~/$f"; done
  if [ -n "$left" ]; then
    echo "teardown FAILED: a spike block is still in$left; backups kept in $D/backup" >&2; exit 1
  fi
  rm -rf "$D"; echo "every startup file is back as it was"
  echo "Shells already open keep the stand-in on PATH until closed: open a new Terminal window."
}

case "${1:-}" in setup) setup;; probe) shift; probe "$@";; report) report;; teardown) teardown;; *) sed -n '2,12p' "$0";; esac
