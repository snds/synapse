// Runs the Tauri CLI with the app's visible name from the brand file (D37), so the name is never
// written into tauri.conf.json. Use it for every Tauri command:
//   npm run tauri dev
//   npm run tauri build -- --debug --bundles app
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { run } from "@tauri-apps/cli";

const brand = JSON.parse(readFileSync(new URL("../../brand/brand.json", import.meta.url), "utf8"));
// A config file, not inline JSON: quoting JSON through Windows' shell is fragile.
const overlay = join(mkdtempSync(join(tmpdir(), "sy-tauri-")), "brand.conf.json");
writeFileSync(overlay, JSON.stringify({ productName: brand.name }));

const [command, ...rest] = process.argv.slice(2);
const args = command && ["dev", "build", "bundle"].includes(command) ? [command, "--config", overlay, ...rest] : process.argv.slice(2);
run(args, "npm run tauri").then(
  (ok) => process.exit(ok === false ? 1 : 0),
  (e) => {
    console.error(e);
    process.exit(1);
  },
);
