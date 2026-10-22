#!/bin/sh
# The drawn emphasis gate: measures every screen in WebKit (the Mac app's engine), in light and
# dark, with scripts/emphasis-audit.swift, then checks that the text levels read apart as drawn
# with scripts/emphasis-audit.mjs --gate. macOS only (it needs WebKit).
#
#   cd app && npm run build && npx vite preview --port 1432 &   (the built page, served)
#   sh scripts/emphasis-check.sh [http://localhost:1432]
set -e
here=$(cd "$(dirname "$0")" && pwd)
base=${1:-http://localhost:1432}
work=${TMPDIR:-/tmp}/emphasis-check
tool="$work/emphasis-audit"
mkdir -p "$work"
swiftc -O "$here/emphasis-audit.swift" -o "$tool"
run() { "$tool" "$base/#$2" "$work/$1-$3" --theme "$3" --js "$4" | tail -1; }
for theme in light dark; do
  run home "/" $theme null
  run health "/health" $theme null
  run health-sheet "/health" $theme "(async()=>{document.querySelector('ul[aria-label=\"Fixes the app makes\"] li button')?.click()})()"
  run skills "/skills" $theme "(async()=>{document.querySelectorAll('section[aria-labelledby^=domain-] button[aria-expanded]').forEach(b=>b.click())})()"
  run skill-sheet "/skills" $theme "(async()=>{document.querySelector('section[aria-labelledby^=domain-] ul button')?.click()})()"
  run projects "/projects" $theme null
  run library "/library" $theme null
  run settings "/settings" $theme null
  run import "/import" $theme null
  run empty "/projects" $theme "(async()=>{const i=document.querySelector('input[aria-label=\"Find a project\"]');const set=Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set;set.call(i,'zzzz');i.dispatchEvent(new Event('input',{bubbles:true}));await new Promise(r=>setTimeout(r,300))})()"
done
node "$here/emphasis-audit.mjs" "$work"/*/samples.json --gate
