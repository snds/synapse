// Emphasis audit: what a screen's text and icons are coded to be, against what WebKit (the Mac
// app's engine) actually draws. For every text run and every icon on the page it records the role
// (the text role class, the component slot, or the size class), the colour and background the CSS
// computes, and then reads the glyph's own pixels from the snapshot, converted to sRGB: the
// background around it, its darkest (or lightest) pixel, and its solid stroke. scripts/
// emphasis-audit.mjs turns both into APCA contrast and compares each role's coded and drawn level.
//
//   mkdir -p "$TMPDIR/wk" && swiftc -O scripts/emphasis-audit.swift -o "$TMPDIR/wk/emphasis-audit"
//   "$TMPDIR/wk/emphasis-audit" <url> <out-dir> [--theme light|dark] [--size 1320x860] [--js '<prepare>']
//
// Serve the built page first (cd app && npm run build && npx vite preview --port 1432). Writes
// <out-dir>/samples.json and <out-dir>/shot.png. `--js` runs before the measure (open a sheet, a
// dialog); transitions are switched off, and a sheet or dialog caught in its entrance is settled.
import AppKit
import WebKit

let args = CommandLine.arguments
guard args.count >= 3, let url = URL(string: args[1]) else {
    print("usage: emphasis-audit <url> <out-dir> [--theme light|dark] [--size WxH] [--js <prepare>]"); exit(2)
}
let outDir = URL(fileURLWithPath: args[2])
try? FileManager.default.createDirectory(at: outDir, withIntermediateDirectories: true)
func opt(_ name: String) -> String? { args.firstIndex(of: name).flatMap { $0 + 1 < args.count ? args[$0 + 1] : nil } }
let theme = opt("--theme") ?? "dark"
let prepare = opt("--js") ?? "null"
let size = opt("--size").map { $0.split(separator: "x").compactMap { Double($0) } }
    .flatMap { $0.count == 2 ? NSSize(width: $0[0], height: $0[1]) : nil } ?? NSSize(width: 1320, height: 860)

let app = NSApplication.shared
app.setActivationPolicy(.prohibited)
let config = WKWebViewConfiguration()
// The app reads its theme from localStorage at start, so it's set before the page's own scripts run.
config.userContentController.addUserScript(WKUserScript(
    source: "try { localStorage.setItem('theme', '\(theme)') } catch {}",
    injectionTime: .atDocumentStart, forMainFrameOnly: true))
let frame = NSRect(origin: NSPoint(x: -20000, y: -20000), size: size)
let window = NSWindow(contentRect: frame, styleMask: [.borderless], backing: .buffered, defer: false)
let web = WKWebView(frame: NSRect(origin: .zero, size: frame.size), configuration: config)
window.contentView = web
window.orderBack(nil)
web.load(URLRequest(url: url))

// Collects every visible text run and icon with what the CSS says about it. Colours go through a
// canvas so oklch(), color-mix() and the rest come back as the sRGB bytes a browser paints.
let collect = """
  const s = document.createElement('style');
  s.textContent = '*,*::before,*::after{transition:none!important;animation:none!important}';
  document.head.appendChild(s);
  await document.fonts.ready;
  await new Promise(r => setTimeout(r, 300));
  await (\(prepare));
  await new Promise(r => setTimeout(r, 600));
  document.querySelectorAll('[data-starting-style]').forEach(e => { e.removeAttribute('data-starting-style'); e.style.opacity = '1'; e.style.translate = '0'; e.style.scale = '1'; });
  await new Promise(r => setTimeout(r, 300));
  const cv = document.createElement('canvas'); cv.width = cv.height = 1;
  const cx = cv.getContext('2d', { willReadFrequently: true });
  const rgba = (c) => { cx.clearRect(0, 0, 1, 1); cx.fillStyle = '#000'; cx.fillStyle = c; cx.fillRect(0, 0, 1, 1); const d = cx.getImageData(0, 0, 1, 1).data; return [d[0], d[1], d[2], +(d[3] / 255).toFixed(3)]; };
  const over = (top, under) => { const a = top[3]; return [0, 1, 2].map(i => Math.round(top[i] * a + under[i] * (1 - a))).concat([1]); };
  const backdrop = (el) => {
    const layers = [];
    for (let e = el; e; e = e.parentElement) {
      const c = rgba(getComputedStyle(e).backgroundColor);
      if (c[3] > 0) { layers.push(c); if (c[3] >= 1) break; }
    }
    let base = [255, 255, 255, 1];
    if (!layers.length || layers[layers.length - 1][3] < 1) base = rgba(getComputedStyle(document.body).backgroundColor);
    return layers.reverse().reduce((u, t) => over(t, u), base);
  };
  const opacityOf = (el) => { let o = 1; for (let e = el; e; e = e.parentElement) o *= +getComputedStyle(e).opacity; return +o.toFixed(3); };
  const roleOf = (el, icon) => {
    for (let e = el, i = 0; e && i < 4; e = e.parentElement, i++) {
      const t = [...e.classList].find(c => c.startsWith('type-') && c !== 'type-measure');
      if (t) return t;
      const slot = e.getAttribute && e.getAttribute('data-slot');
      if (slot && slot !== 'icon') return 'slot:' + slot;
      if (i === 0) { const z = [...e.classList].find(c => /^text-(xs|sm|base|lg|xl)$/.test(c)); if (z) return 'tw:' + z; }
    }
    return icon ? 'icon' : 'tag:' + el.tagName.toLowerCase();
  };
  const root = getComputedStyle(document.documentElement);
  const mutedInk = rgba(root.getPropertyValue('--muted-foreground'));
  const fgInk = rgba(root.getPropertyValue('--foreground'));
  const same = (a, b) => Math.abs(a[0] - b[0]) + Math.abs(a[1] - b[1]) + Math.abs(a[2] - b[2]) <= 6;
  // Each text level's ink as this element sees it: a fill re-points --muted-foreground for its
  // content, so the comparison is made against the element's own custom properties.
  const levelOf = (el, ink) => {
    const cs = getComputedStyle(el), v = (n) => cs.getPropertyValue(n).trim();
    if (same(ink, rgba(v('--foreground') || 'transparent'))) return 5;
    if (v('--support-foreground') && same(ink, rgba(v('--support-foreground')))) return 4;
    if (same(ink, rgba(v('--muted-foreground') || 'transparent'))) return 3;
    return 0;
  };
  const W = innerWidth, H = innerHeight, out = [];
  const keep = (r) => r.width >= 2 && r.height >= 4 && r.right > 0 && r.bottom > 0 && r.left < W && r.top < H;
  const record = (el, rect, text, icon) => {
    const cs = getComputedStyle(el), ink = rgba(cs.color), op = opacityOf(el), bg = backdrop(el);
    const drawn = over([ink[0], ink[1], ink[2], ink[3] * op], bg);
    out.push({ role: roleOf(el, icon), icon, text: text.slice(0, 40), x: rect.left, y: rect.top, w: rect.width, h: rect.height,
      size: parseFloat(cs.fontSize), weight: +cs.fontWeight, upper: cs.textTransform === 'uppercase', tracking: cs.letterSpacing,
      ink, opacity: op, bg, drawn, muted: same(ink, mutedInk), primary: same(ink, fgInk), level: levelOf(el, ink) });
  };
  const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let n = walk.nextNode(); n; n = walk.nextNode()) {
    const el = n.parentElement;
    if (!el || !n.textContent.trim() || el.closest('svg,script,style,[aria-hidden=true] svg') || getComputedStyle(el).visibility === 'hidden') continue;
    const range = document.createRange(); range.selectNodeContents(n);
    const r = range.getClientRects()[0];
    if (r && keep(r)) record(el, r, n.textContent.trim(), false);
  }
  for (const svg of document.querySelectorAll('svg[data-slot=icon]')) {
    const r = svg.getBoundingClientRect();
    if (keep(r)) record(svg, r, svg.textContent.trim(), true);
  }
  return JSON.stringify({ theme: '\(theme)', url: location.href, width: W, height: H, muted: mutedInk, foreground: fgInk, samples: out });
"""

struct Px { var r: Double; var g: Double; var b: Double }
func lum(_ p: Px) -> Double {
    func lin(_ c: Double) -> Double { let v = c / 255; return v <= 0.04045 ? v / 12.92 : pow((v + 0.055) / 1.055, 2.4) }
    return 0.2126 * lin(p.r) + 0.7152 * lin(p.g) + 0.0722 * lin(p.b)
}

DispatchQueue.main.asyncAfter(deadline: .now() + 5) {
    web.callAsyncJavaScript(collect, arguments: [:], in: nil, in: .page) { result in
        guard case .success(let value) = result, let json = value as? String,
              var doc = (try? JSONSerialization.jsonObject(with: Data(json.utf8))) as? [String: Any],
              var samples = doc["samples"] as? [[String: Any]] else {
            print("collect failed: \(result)"); exit(1)
        }
        web.takeSnapshot(with: nil) { image, _ in
            guard let image, let tiff = image.tiffRepresentation, let raw = NSBitmapImageRep(data: tiff),
                  let rep = raw.converting(to: .sRGB, renderingIntent: .default) else { print("no snapshot"); exit(1) }
            let scale = Double(rep.pixelsWide) / Double(size.width)
            // Each glyph's own pixels: the background is the commonest colour in its box, the ink is
            // what departs from it most, and the stroke is the pixels at least half as far out.
            for i in samples.indices {
                let s = samples[i]
                guard let x = s["x"] as? Double, let y = s["y"] as? Double, let w = s["w"] as? Double, let h = s["h"] as? Double else { continue }
                let x0 = max(0, Int(x * scale)), y0 = max(0, Int(y * scale))
                let x1 = min(rep.pixelsWide, Int((x + w) * scale)), y1 = min(rep.pixelsHigh, Int((y + h) * scale))
                guard x1 > x0 + 1, y1 > y0 + 1 else { continue }
                var px: [Px] = []
                var bins: [Int: (Int, Px)] = [:]
                for yy in y0..<y1 { for xx in x0..<x1 {
                    guard let c = rep.colorAt(x: xx, y: yy) else { continue }
                    let p = Px(r: Double(c.redComponent) * 255, g: Double(c.greenComponent) * 255, b: Double(c.blueComponent) * 255)
                    px.append(p)
                    let k = (Int(p.r) >> 3) << 10 | (Int(p.g) >> 3) << 5 | (Int(p.b) >> 3)
                    let e = bins[k] ?? (0, Px(r: 0, g: 0, b: 0))
                    bins[k] = (e.0 + 1, Px(r: e.1.r + p.r, g: e.1.g + p.g, b: e.1.b + p.b))
                } }
                guard let top = bins.max(by: { $0.value.0 < $1.value.0 }) else { continue }
                let n = Double(top.value.0)
                let bg = Px(r: top.value.1.r / n, g: top.value.1.g / n, b: top.value.1.b / n)
                let yb = lum(bg)
                let dist = px.map { abs(lum($0) - yb) }
                let sorted = dist.sorted()
                let peakD = sorted[min(sorted.count - 1, Int(Double(sorted.count) * 0.995))]
                guard peakD > 0.002 else { continue }
                let peak = px[dist.firstIndex(where: { $0 >= peakD })!]
                let core = zip(px, dist).filter { $0.1 >= peakD * 0.5 }.map { $0.0 }
                let cm = core.reduce(Px(r: 0, g: 0, b: 0)) { Px(r: $0.r + $1.r, g: $0.g + $1.g, b: $0.b + $1.b) }
                let cn = Double(max(1, core.count))
                let coverage = Double(dist.filter { $0 >= peakD * 0.1 }.count) / Double(dist.count)
                samples[i]["px"] = ["bg": [bg.r, bg.g, bg.b].map { $0.rounded() }, "peak": [peak.r, peak.g, peak.b].map { $0.rounded() },
                                    "core": [cm.r / cn, cm.g / cn, cm.b / cn].map { $0.rounded() }, "coverage": (coverage * 1000).rounded() / 1000]
            }
            doc["samples"] = samples
            doc["scale"] = scale
            do {
                try JSONSerialization.data(withJSONObject: doc, options: [.prettyPrinted]).write(to: outDir.appendingPathComponent("samples.json"))
                try rep.representation(using: .png, properties: [:])!.write(to: outDir.appendingPathComponent("shot.png"))
                print("measured \(samples.count) samples → \(outDir.path)"); exit(0)
            } catch { print("can't write: \(error)"); exit(1) }
        }
    }
}
app.run()
