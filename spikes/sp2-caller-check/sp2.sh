#!/usr/bin/env bash
# SP2: build a stand-in access process (server) and caller (client), sign them with your Apple
# Development certificate, and check which callers the server accepts by code signature.
# Runs on the Mac only; writes only to a temporary folder. Usage: spikes/sp2-caller-check/sp2.sh
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
SHA=$(security find-identity -v -p codesigning | awk '/"Apple Development:/{print $2; exit}')
[ -n "$SHA" ] || { echo "no valid Apple Development identity (security find-identity -v -p codesigning)"; exit 1; }
T=$(mktemp -d); SOCK="$T/sp2.sock"; SRV=""
trap '[ -n "$SRV" ] && { kill $SRV 2>/dev/null; wait $SRV 2>/dev/null; }; rm -rf "$T"' EXIT
IDENT=design.snds.sp2.helper

echo "== build and sign"
swiftc -O "$HERE/server.swift" -o "$T/server"
swiftc -O "$HERE/client.swift" -o "$T/client"
codesign --force --options runtime -s "$SHA" -i design.snds.sp2.server "$T/server"
TEAM=$(codesign -dv "$T/server" 2>&1 | sed -n 's/^TeamIdentifier=//p')
echo "team from the signature: $TEAM"

mk() { # <name> <how>: a copy of the client, signed one way
  cp "$T/client" "$T/$1"
  case "$2" in
    ours)       codesign --force --options runtime -s "$SHA" -i "$IDENT" "$T/$1" ;;
    other-id)   codesign --force --options runtime -s "$SHA" -i design.snds.sp2.other "$T/$1" ;;
    adhoc)      codesign --force -s - -i "$IDENT" "$T/$1" ;;
    tampered)   codesign --force --options runtime -s "$SHA" -i "$IDENT" "$T/$1"
                # flip one byte in the middle of the program after signing
                python3 - "$T/$1" <<'PY'
import sys
p = sys.argv[1]; b = bytearray(open(p, "rb").read()); i = len(b) // 2; b[i] ^= 0xFF; open(p, "wb").write(b)
PY
                ;;
  esac
}
mk helper ours; mk other-id other-id; mk adhoc adhoc; mk tampered tampered

"$T/server" "$SOCK" "$TEAM" "$IDENT" > "$T/server.log" 2>&1 & SRV=$!
for _ in $(seq 1 50); do [ -S "$SOCK" ] && break; sleep 0.1; done

echo "== callers"
call() { # <label> <command...>
  local out rc
  out=$("${@:2}" "$SOCK" 2>&1) && rc=0 || rc=$?
  if [ -z "$out" ]; then out="(no answer; exit $rc$([ $rc -ge 128 ] && echo ", killed by the OS"))"; fi
  printf '%-34s %s\n' "$1" "$(echo "$out" | head -1)"
}
call "our helper (team, identifier)" "$T/helper"
call "our team, another identifier" "$T/other-id"
call "ad hoc signed, same identifier" "$T/adhoc"
call "our helper, changed after signing" "$T/tampered"
call "a script (python3)" python3 -c 'import socket,sys; s=socket.socket(socket.AF_UNIX); s.connect(sys.argv[1]); print(s.recv(4096).decode(), end="")'

echo "== timing: our helper, 100 calls"
for _ in $(seq 1 100); do "$T/helper" "$SOCK"; done | awk -F'\t' '{gsub(/ µs/,"",$3); print $3}' | sort -n | awk '{a[NR]=$1} END {printf "check inside the server: p50 %d µs, p95 %d µs, max %d µs\n", a[int(NR*0.5)], a[int(NR*0.95)], a[NR]}'
