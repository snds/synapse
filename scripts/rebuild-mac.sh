#!/bin/bash
# Rebuilds the Mac app from main and opens it, saying which step stopped if one does.
#
#   bash scripts/rebuild-mac.sh [--trust <tool>]
#
# Steps: quit the running app and service, pull main here and in the workspace, build the CLI,
# install the app's packages (npm ci),
# build the app bundle, sign it (scripts/sign-mac.py), install it to ~/Applications/<name>.app
# (ditto to a temp sibling, then renamed over the old copy), open the installed copy and wait
# until it runs. The app never runs from the build output, so a later build can't rewrite it. The
# bundle carries its own `sy` beside the service: the copy the agent apps' entries run. This install
# is the only thing that changes it. Once you have registered that `sy` yourself, each rebuild keeps
# it accepted (D272): after signing, it adds the new build's SHA-256 to your entry with
# `sy-access register helper <installed sy> --next <new build's sy>`. That never registers a
# program: with no entry of yours it changes nothing, and the last step prints the line to run. --trust then
# runs `sy harness trust-tool <workspace> <tool>`, which asks you to confirm in this terminal.
# The workspace is SY_WORKSPACE, or the `workspace` folder beside this repo. macOS only; run it
# outside any sandbox (signing needs the keychain).
set -u
repo=$(cd "$(dirname "$0")/.." && pwd)
workspace=${SY_WORKSPACE:-$(dirname "$repo")/workspace}
name=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["name"])' "$repo/brand/brand.json")
app="$repo/target/release/bundle/macos/$name.app"
installed="$HOME/Applications/$name.app"
trust=""
if [ "${1:-}" = "--trust" ]; then trust=${2:?"--trust needs a tool id, e.g. vqa"}; fi

step() { printf '\n== %s\n' "$1"; current=$1; }
stop() { printf '\nrebuild stopped at: %s\n' "$current" >&2; exit 1; }

step "quit $name and its service"
osascript -e "quit app \"$name\"" 2>/dev/null
pkill -x sy-service 2>/dev/null
for _ in 1 2 3 4 5 6 7 8 9 10; do
  pgrep -x sy-app >/dev/null || pgrep -x sy-service >/dev/null || break
  sleep 1
done
pgrep -x sy-app >/dev/null && { pkill -x sy-app; sleep 1; }

step "pull the workspace ($workspace)"
# Agent sessions on this Mac commit to the workspace and leave edits in it, so a fast-forward-only
# pull often can't run. Put local commits on top of main, with edits set aside and put back. If that
# conflicts, leave the workspace as it was and build anyway: the app doesn't need the newest workspace.
before=$(git -C "$workspace" rev-parse HEAD)
stashes=$(git -C "$workspace" stash list | wc -l)
if ! git -C "$workspace" pull --rebase --autostash; then
  git -C "$workspace" rebase --abort 2>/dev/null
  printf '\nthe workspace conflicts with main, so it was left as it was; building anyway\n' >&2
elif [ "$(git -C "$workspace" stash list | wc -l)" -gt "$stashes" ]; then
  # The pull worked but the edits it set aside clash with main: undo the pull and put them back.
  git -C "$workspace" reset -q --hard "$before" && git -C "$workspace" stash pop -q
  printf '\nthe workspace edits conflict with main, so it was left as it was; building anyway\n' >&2
fi
step "pull main"
git -C "$repo" switch main && git -C "$repo" pull --ff-only || stop
step "build the CLI"
(cd "$repo" && cargo build -p sy) || stop
step "install the app's packages"
# A clean install from the lockfile every time: a fresh clone has none, and packages left from an
# older main (a new Unicron build, say) make the type check fail in nearly every file.
(cd "$repo/app" && npm ci --no-audit --no-fund) || stop
step "build the app"
(cd "$repo/app" && npm run tauri build -- --bundles app) || stop
[ -d "$app" ] || { echo "no bundle at $app" >&2; stop; }
step "sign the app"
python3 "$repo/scripts/sign-mac.py" "$app" || stop

step "keep the installed sy accepted"
# D272, as D202 does for the app: the new build's hash joins the entry you registered for the
# installed path, before the install swaps it in. Nothing is registered here; a path you never
# registered stays unregistered, and a failure only means the last step's line is yours to run.
sy_new=$(ls -d "$app"/Contents/Library/LoginItems/*.app/Contents/MacOS/sy 2>/dev/null | head -1)
sy_installed=${sy_new:+$installed${sy_new#"$app"}}
access="$HOME/Applications/$name Access.app/Contents/MacOS/sy-access"
[ -x "$access" ] || access="$repo/target/debug/sy-access"
carried=""
if [ -n "$sy_new" ] && [ -x "$access" ]; then
  said=$("$access" register helper "$sy_installed" --next "$sy_new" 2>&1)
  printf '%s\n' "$said"
  case "$said" in
    *"is accepted there too"*) carried=yes ;;
    *"isn't registered as"*) ;;
    *) echo "carrying the build forward failed; the last step checks what that left" >&2 ;;
  esac
elif [ -n "$sy_new" ]; then
  echo "no sy-access at $access, so nothing was carried forward" >&2
fi

# The app too (D202): without its new hash, "ask first", connecting an identity and the access lock
# are refused after a rebuild until you register the app again.
if [ -x "$access" ]; then
  "$access" register ui "$installed/Contents/MacOS/sy-app" --next "$app/Contents/MacOS/sy-app" 2>&1
fi

step "install $name to $installed"
mkdir -p "$HOME/Applications" || stop
rm -rf "$installed.new-$$" "$installed.old-$$"
ditto "$app" "$installed.new-$$" || { rm -rf "$installed.new-$$"; stop; }
if [ -e "$installed" ]; then mv "$installed" "$installed.old-$$" || stop; fi
mv "$installed.new-$$" "$installed" || { [ -e "$installed.old-$$" ] && mv "$installed.old-$$" "$installed"; stop; }
rm -rf "$installed.old-$$"

step "open $name"
open "$installed" || stop
for _ in $(seq 1 20); do pgrep -x sy-app >/dev/null && break; sleep 0.5; done
if pgrep -x sy-app >/dev/null; then
  echo "$name is running"
else
  echo "$name didn't start; showing it in Finder. Its crash reports are in ~/Library/Logs/DiagnosticReports." >&2
  open -R "$installed"
  stop
fi

step "sy for the agent apps"
# The access process knows a helper by its path and SHA-256, and only you register one. The step
# above may say it carried the build forward and still leave the installed copy refused: its write
# can fail (a sandboxed run can't write the access folder), or something else installed a build in
# between. So check what is installed now against what the access process accepts (L8.11), instead
# of trusting the earlier message.
if [ -n "$sy_installed" ] && [ -f "$sy_installed" ] && [ -x "$access" ]; then
  now=$(shasum -a 256 "$sy_installed" | cut -c1-16)
  # `sy-access helpers` prints: role, path, the first 16 hex of the hash, then "next <16 hex>".
  if "$access" helpers 2>/dev/null | awk -F'\t' -v p="$sy_installed" -v h="$now" \
      '$1 == "Helper" && $2 == p && ($3 == h || $4 == "next " h) { ok = 1 } END { exit !ok }'; then
    carried=yes
  else
    if [ -n "$carried" ]; then
      echo "The step above said it carried this build forward, but the installed sy ($now) isn't accepted." >&2
    fi
    carried=""
  fi
fi
if [ -z "$sy_installed" ]; then
  echo "this bundle has no sy beside its service, so the agent apps' entries keep the sy they had" >&2
elif [ -n "$carried" ]; then
  echo "The agent apps' entries run: $sy_installed"
  echo "The access process accepts it (checked against the installed copy). Nothing to run."
else
  echo "The agent apps' entries run: $sy_installed"
  echo "It isn't registered yet. Register it once, in this terminal; later rebuilds keep it accepted:"
  printf '  %q register helper %q\n' "$access" "$sy_installed"
  echo "Then point the entries at it (the app's Settings → Agent apps does the same):"
  printf '  %q access surfaces --apply\n' "$sy_installed"
fi

if [ -n "$trust" ]; then
  step "trust $trust"
  "$repo/target/debug/sy" harness trust-tool "$workspace" "$trust" || stop
fi
