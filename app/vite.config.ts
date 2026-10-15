import path from "node:path";
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

// Same setup as Fontface. The app reads its name from ../brand/brand.json (D37), so Vite may
// read one level up. Stage 2 adds the Tauri shell and its fixed dev port.
export default defineConfig({
  plugins: [react(), tailwindcss()],
  resolve: { alias: { "@": path.resolve(__dirname, "./src"), "@brand": path.resolve(__dirname, "../brand") } },
  server: { port: 1430, strictPort: true, fs: { allow: [".."] } },
  clearScreen: false,
});
