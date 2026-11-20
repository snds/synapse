// Runs the Tauri CLI with the app's visible name from the brand file (D37), so the name is never
// written into tauri.conf.json. Use it for every Tauri command:
//   npm run tauri dev
//   npm run tauri build -- --debug --bundles app
//
// On the Mac, a build also makes the service's helper app (D91, Stage 2 items 3 and 16): the
// service in its own bundle, with its own bundle ID and no Dock icon, placed in the app's
// Contents/Library/LoginItems. The app starts it from there, and its launch agent points there.
// The CLI (`sy`) goes in beside the service: it is the copy the agent apps' entries run, so it
// changes only when the app is rebuilt and installed, never on a plain `cargo build`.
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { run } from "@tauri-apps/cli";

const brand = JSON.parse(readFileSync(new URL("../../brand/brand.json", import.meta.url), "utf8"));
const repo = fileURLToPath(new URL("../../", import.meta.url));
const staging = mkdtempSync(join(tmpdir(), "sy-tauri-"));
// A config file, not inline JSON: quoting JSON through Windows' shell is fragile.
const overlay = join(staging, "brand.conf.json");
const config = { productName: brand.name };

const xml = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

/** The service as a helper app, built and staged for the bundle. Returns its staged path. */
function helperApp(debug) {
  execFileSync("cargo", ["build", "-p", "sy-service", "-p", "sy", ...(debug ? [] : ["--release"])], { cwd: repo, stdio: "inherit" });
  const version = JSON.parse(readFileSync(new URL("../src-tauri/tauri.conf.json", import.meta.url), "utf8")).version;
  const name = `${brand.name} Service`;
  const app = join(staging, `${name}.app`);
  mkdirSync(join(app, "Contents", "MacOS"), { recursive: true });
  mkdirSync(join(app, "Contents", "Resources"), { recursive: true });
  // The service, then the CLI beside it, where the service looks for it (`keeper::sy_beside`).
  for (const program of ["sy-service", "sy"]) {
    copyFileSync(join(repo, "target", debug ? "debug" : "release", program), join(app, "Contents", "MacOS", program));
    execFileSync("chmod", ["755", join(app, "Contents", "MacOS", program)]);
  }
  copyFileSync(new URL("../src-tauri/icons/icon.icns", import.meta.url), join(app, "Contents", "Resources", "icon.icns"));
  writeFileSync(
    join(app, "Contents", "Info.plist"),
    `<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>design.snds.sy.service</string>
  <key>CFBundleName</key><string>${xml(name)}</string>
  <key>CFBundleDisplayName</key><string>${xml(name)}</string>
  <key>CFBundleExecutable</key><string>sy-service</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${version}</string>
  <key>CFBundleVersion</key><string>${version}</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>LSUIElement</key><true/>
  <key>NSLocalNetworkUsageDescription</key><string>Synapse reaches your home server and your other devices on this network, so they stay in sync.</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
`,
  );
  // Sign the helper as a bundle, so its signature names it design.snds.sy.service and seals its
  // Info.plist. Signed only as a loose binary, macOS knew it by a per-build name and couldn't
  // ask for Local Network access: it refused the service's connections silently (X15d). Ad hoc
  // unless a signing identity is set; the release pipeline signs it properly.
  execFileSync("codesign", ["--force", "--sign", process.env.APPLE_SIGNING_IDENTITY || "-", app], { stdio: "inherit" });
  return { app, name };
}

const [command, ...rest] = process.argv.slice(2);
if (command === "build" && process.platform === "darwin") {
  const { app, name } = helperApp(rest.includes("--debug"));
  // Sign the app as a bundle too ("-" is ad hoc), so macOS knows it as design.snds.sy with its
  // Info.plist sealed: it runs the service, so macOS asks it for the service's Local Network
  // access. Linker-signed, it had a new identity every build and macOS refused silently (X15d).
  // A real identity in APPLE_SIGNING_IDENTITY replaces "-".
  config.bundle = {
    macOS: {
      files: { [`Library/LoginItems/${name}.app`]: app },
      signingIdentity: process.env.APPLE_SIGNING_IDENTITY || "-",
    },
  };
}
writeFileSync(overlay, JSON.stringify(config));
const args = command && ["dev", "build", "bundle"].includes(command) ? [command, "--config", overlay, ...rest] : process.argv.slice(2);
run(args, "npm run tauri").then(
  (ok) => process.exit(ok === false ? 1 : 0),
  (e) => {
    console.error(e);
    process.exit(1);
  },
);
