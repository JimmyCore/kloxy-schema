import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Resolve the shared font packages, including Windows file URLs with a drive letter.
const fontUrl = new URL("../", import.meta.resolve("@fontsource-variable/geist"));
const fontDirectory = decodeURIComponent(fontUrl.pathname).replace(/^\/([A-Za-z]:)/, "$1");

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    // Only the shared font directory needs access outside a linked worktree.
    fs: { allow: [".", fontDirectory] },
  },
  build: { target: "es2022", outDir: "dist", emptyOutDir: true },
});
