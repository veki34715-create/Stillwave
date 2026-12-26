import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { resolve } from "node:path";

// The desktop build is shipped inside the Tauri binary: everything is bundled
// locally (no CDN, no dev server). index.html is the main window, island.html
// is the always-on-top mini controls window.
export default defineConfig({
  plugins: [react()],
  base: "/",
  build: {
    outDir: "dist",
    emptyOutDir: true,
    target: "es2022",
    rollupOptions: {
      input: {
        main: resolve(import.meta.dirname, "index.html"),
        island: resolve(import.meta.dirname, "island.html"),
      },
    },
  },
});
