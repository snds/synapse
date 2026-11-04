#!/usr/bin/env bash
# SP3: what a signed command-line program can do with the keychain and the Secure Enclave on the
# free Personal Team. Stores one stand-in value in your login keychain, checks who can read it,
# then deletes it. Mac only. Usage: spikes/sp3-keychain/sp3.sh
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
SHA=$(security find-identity -v -p codesigning | awk '/"Apple Development:/{print $2; exit}')
[ -n "$SHA" ] || { echo "no valid Apple Development identity"; exit 1; }
T=$(mktemp -d); trap '"$T/sp3" delete >/dev/null 2>&1 || true; rm -rf "$T"' EXIT
swiftc -O "$HERE/sp3.swift" -o "$T/sp3"
codesign --force --options runtime -s "$SHA" -i design.snds.sp3 "$T/sp3"

echo "== the login keychain"
"$T/sp3" store
"$T/sp3" read
echo
echo "Next, another program (macOS's own 'security' tool) asks for the same item."
echo "A dialog should ask whether to allow 'security'. Click DENY."
read -r -p "Press Return to continue… " _
if security find-generic-password -s design.snds.sp3 -a canary -w >/dev/null 2>&1; then
  echo "another program: READ IT (the access list didn't hold)"
else
  echo "another program: refused (dialog denied, or the OS refused outright)"
fi
echo
echo "== the data protection keychain (access groups)"
"$T/sp3" dp
echo
echo "== the Secure Enclave"
"$T/sp3" se-ephemeral
"$T/sp3" se-permanent
echo
"$T/sp3" delete
