import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Tauri lädt im Entwicklungsmodus von diesem Server, im Release-Build aus `dist/` (im Programm eingebettet).
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: { target: "es2022", outDir: "dist", emptyOutDir: true },
});
