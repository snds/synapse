// Renders a page in WebKit, the engine the Mac app's window uses, off screen, and saves it as a PNG.
// The app's other checks run in Chrome; this one catches what only WebKit gets wrong (Unicron's
// icons drew nowhere in WebKit until 0.13.1, while every Chrome check passed).
//
//   mkdir -p "$TMPDIR/wk" && swiftc -O scripts/webkit-shot.swift -o "$TMPDIR/wk/webkit-shot"
//   "$TMPDIR/wk/webkit-shot" http://localhost:1432/#/health out.png [--js '<expression>'] [--size 1320x860]
//
// (Its own folder: WebKit keeps a cache folder named after the program beside it.)
//
// Serve the built page first (cd app && npm run build && npx vite preview --port 1432). Off screen,
// WebKit doesn't run CSS transitions, so they're switched off here: otherwise anything with
// `transition-all` keeps its starting colour. `--js` is awaited and its value printed.
import AppKit
import WebKit

let args = CommandLine.arguments
guard args.count >= 3, let url = URL(string: args[1]) else {
    print("usage: webkit-shot <url> <out.png> [--js <expression>]"); exit(2)
}
let out = args[2]
let js = args.firstIndex(of: "--js").flatMap { $0 + 1 < args.count ? args[$0 + 1] : nil } ?? "'rendered'"
// The window's size in points; the app's own window opens at 1320×860.
let size = args.firstIndex(of: "--size").flatMap { $0 + 1 < args.count ? args[$0 + 1] : nil }
    .map { $0.split(separator: "x").compactMap { Double($0) } }
    .flatMap { $0.count == 2 ? NSSize(width: $0[0], height: $0[1]) : nil } ?? NSSize(width: 1100, height: 700)

let app = NSApplication.shared
app.setActivationPolicy(.prohibited)
let frame = NSRect(origin: NSPoint(x: -20000, y: -20000), size: size)
let window = NSWindow(contentRect: frame, styleMask: [.borderless], backing: .buffered, defer: false)
let web = WKWebView(frame: NSRect(origin: .zero, size: frame.size))
window.contentView = web
window.orderBack(nil)
web.load(URLRequest(url: url))

let still = """
  const s = document.createElement('style');
  s.textContent = '*,*::before,*::after{transition:none!important;animation:none!important}';
  document.head.appendChild(s);
  await document.fonts.ready;
  await new Promise(r => setTimeout(r, 300));
  return String(await (\(js)));
"""
DispatchQueue.main.asyncAfter(deadline: .now() + 5) {
    web.callAsyncJavaScript(still, arguments: [:], in: nil, in: .page) { result in
        switch result {
        case .success(let value): print(value)
        case .failure(let error): print("script error: \(error.localizedDescription)")
        }
        web.takeSnapshot(with: nil) { image, error in
            guard let image, let tiff = image.tiffRepresentation, let rep = NSBitmapImageRep(data: tiff),
                  let png = rep.representation(using: .png, properties: [:]) else {
                print("no snapshot: \(error?.localizedDescription ?? "unknown")"); exit(1)
            }
            do { try png.write(to: URL(fileURLWithPath: out)); print("saved \(out)"); exit(0) }
            catch { print("can't write \(out): \(error)"); exit(1) }
        }
    }
}
app.run()
