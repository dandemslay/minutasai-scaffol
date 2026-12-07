import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  // Rutas relativas: el build funciona en local y bajo cualquier subcarpeta
  // (por ejemplo GitHub Pages en /minutasai-scaffol/).
  base: "./",
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    // Evita EBUSY: cargo copia el sidecar ffmpeg en target/debug mientras vite lo observa
    watch: { ignored: ["**/src-tauri/**"] },
  },
});
