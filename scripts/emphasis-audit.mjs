#!/usr/bin/env node
// Emphasis audit, the numbers: reads the samples scripts/emphasis-audit.swift measured in WebKit and
// gives each text role and icon kind three APCA contrasts, coded against drawn:
//
// - coded: the colour the CSS computes, through every opacity on the way, over the background the
//   CSS composites. What a token check (Unicron's contrast.mjs, the app's axe run) validates.
// - peak: the glyph's own strongest pixel against the pixels around it. The most the eye can get.
// - stroke: the mean of the pixels at least half as far from the background as the peak, the body
//   of each stroke. Thin, small type never reaches its ink: antialiasing spreads it over the edge.
//
// Then it lines the roles up by stroke contrast, so you can see which ones actually read as a level
// apart and which collapse into one.
//
// With --gate it fails (exit 1) unless the text levels read apart as drawn: each level's roles
// within SPREAD of each other, and each level at least GAP above the next (medians of the
// drawn stroke contrast). Levels come from the ink: --foreground 5, --support-foreground 4,
// --muted-foreground 3 (as each element sees them).
//
//   node scripts/emphasis-audit.mjs <samples.json>... [--json <out.json>] [--gate]
import fs from "node:fs"
import path from "node:path"
import { fileURLToPath } from "node:url"

const here = path.dirname(fileURLToPath(import.meta.url))
const { APCAcontrast, sRGBtoY } = await import(path.join(here, "..", "app", "node_modules", "apca-w3", "src", "apca-w3.js"))

const args = process.argv.slice(2)
const jsonOut = args.includes("--json") ? args[args.indexOf("--json") + 1] : null
const gate = args.includes("--gate")
const files = args.filter((a, i) => a !== "--json" && a !== "--gate" && args[i - 1] !== "--json")
const lc = (fg, bg) => Math.abs(APCAcontrast(sRGBtoY(fg.slice(0, 3)), sRGBtoY(bg.slice(0, 3))))
const median = (xs) => {
  const s = [...xs].sort((a, b) => a - b)
  return s.length ? (s.length % 2 ? s[(s.length - 1) / 2] : (s[s.length / 2 - 1] + s[s.length / 2]) / 2) : NaN
}

const rows = []
for (const f of files) {
  const doc = JSON.parse(fs.readFileSync(f, "utf8"))
  const screen = path.basename(path.dirname(f))
  for (const s of doc.samples) {
    if (!s.px) continue
    const kind = s.icon ? `icon (${s.muted ? "muted" : s.primary ? "primary" : "other"} ink)` : `${s.role}${s.muted ? " · muted" : s.primary ? "" : " · other ink"}`
    rows.push({
      screen, theme: doc.theme, kind, level: s.level ?? 0, role: s.role, icon: s.icon, text: s.text, size: s.size, weight: s.weight, upper: s.upper,
      opacity: s.opacity, coded: lc(s.drawn, s.bg), peak: lc(s.px.peak, s.px.bg), stroke: lc(s.px.core, s.px.bg),
      bgDiff: Math.abs(sRGBtoY(s.bg.slice(0, 3)) - sRGBtoY(s.px.bg)),
    })
  }
}

// One line per kind and theme: how many, the type, and the three contrasts (medians).
const groups = new Map()
for (const r of rows) {
  const k = `${r.theme}\t${r.kind}`
  groups.set(k, [...(groups.get(k) ?? []), r])
}
const table = [...groups.entries()].map(([k, rs]) => {
  const [theme, kind] = k.split("\t")
  return {
    theme, kind, n: rs.length,
    size: median(rs.map((r) => r.size)), weight: median(rs.map((r) => r.weight)), upper: rs.some((r) => r.upper),
    opacity: Math.min(...rs.map((r) => r.opacity)),
    coded: median(rs.map((r) => r.coded)), peak: median(rs.map((r) => r.peak)), stroke: median(rs.map((r) => r.stroke)),
    example: rs[0].text,
  }
}).filter((g) => g.n >= 2).sort((a, b) => a.theme.localeCompare(b.theme) || b.stroke - a.stroke)

const f1 = (x) => (Number.isFinite(x) ? x.toFixed(1) : "—")
for (const theme of ["light", "dark"]) {
  const t = table.filter((g) => g.theme === theme)
  if (!t.length) continue
  console.log(`\n${theme}: role (by drawn stroke contrast)            n   px/wt   coded  peak  stroke  lost   opacity  example`)
  for (const g of t) {
    console.log(
      `  ${g.kind.padEnd(44).slice(0, 44)} ${String(g.n).padStart(3)}  ${`${g.size}/${g.weight}${g.upper ? "↑" : ""}`.padStart(7)}  ${f1(g.coded).padStart(5)} ${f1(g.peak).padStart(5)} ${f1(g.stroke).padStart(6)}  ${f1(g.coded - g.stroke).padStart(5)}  ${String(g.opacity).padStart(6)}  ${g.example}`
    )
  }
}
if (jsonOut) fs.writeFileSync(jsonOut, JSON.stringify({ rows, table }, null, 2))

// ── The gate ──────────────────────────────────────────────────────────────────────────────────
// Adjacent levels at least GAP apart as drawn (their medians), and never overlapping: the weakest
// role of a level still draws at least MARGIN above the strongest role of the level below. Roles
// inside one level may differ by size and weight (14px tabs draw stronger than 12px meta); what
// has to hold is that no role blurs into the next level. Roles with fewer than MIN runs are left out.
const GAP = 12, MARGIN = 4, MIN = 3
if (gate) {
  let misses = 0
  for (const theme of ["light", "dark"]) {
    const levels = {}
    const byRole = new Map()
    for (const r of rows.filter((r) => r.theme === theme && r.level >= 3)) {
      const k = `${r.level}\t${r.icon ? "icon" : r.role}`
      byRole.set(k, [...(byRole.get(k) ?? []), r.stroke])
    }
    for (const [k, xs] of byRole) {
      if (xs.length < MIN) continue
      const [lvl, role] = k.split("\t")
      ;(levels[lvl] ??= []).push({ role, drawn: median(xs), n: xs.length })
    }
    console.log(`\n${theme}: drawn text levels (gate: medians ${GAP} apart, no overlap within ${MARGIN})`)
    const order = Object.keys(levels).sort((a, b) => b - a)
    for (const lvl of order) {
      const rs = levels[lvl].sort((a, b) => b.drawn - a.drawn)
      console.log(`  level ${lvl}: median ${f1(median(rs.map((r) => r.drawn)))}, ${f1(rs[rs.length - 1].drawn)}–${f1(rs[0].drawn)}  ${rs.map((r) => `${r.role} ${f1(r.drawn)}`).join(" · ")}`)
    }
    for (let i = 0; i + 1 < order.length; i++) {
      const up = levels[order[i]].map((r) => r.drawn), down = levels[order[i + 1]].map((r) => r.drawn)
      const gap = median(up) - median(down), margin = Math.min(...up) - Math.max(...down)
      const ok = gap >= GAP && margin >= MARGIN
      if (!ok) misses++
      console.log(`  level ${order[i]} over ${order[i + 1]}: medians ${f1(gap)} apart, weakest over strongest by ${f1(margin)}  ${ok ? "pass" : "FAIL"}`)
    }
  }
  if (misses) {
    console.error(`✗ emphasis: ${misses} misses`)
    process.exit(1)
  }
  console.log("✓ emphasis: the text levels read apart as drawn")
}
