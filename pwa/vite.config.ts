import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

// The phone web app. The relay serves its build (L5.10); Warpcore can too. It reads the desktop
// app's theme layer from ../app, so both draw Synapse's colours from one file.
export default defineConfig({
  plugins: [react(), tailwindcss()],
  server: { port: 1440, strictPort: true, fs: { allow: [".."] } },
  clearScreen: false,
});
