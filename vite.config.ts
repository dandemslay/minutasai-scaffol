import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    // Evita EBUSY: cargo copia el sidecar ffmpeg en target/debug mientras vite lo observa
    watch: { ignored: ["**/src-tauri/**"] },
  },
});
