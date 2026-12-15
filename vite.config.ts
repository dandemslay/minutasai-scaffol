import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
import { VitePWA } from "vite-plugin-pwa";

/**
 * ONNX Runtime (el motor de Whisper) resuelve su `.mjs` y su `.wasm` desde
 * jsdelivr en el navegador — así lo decide su propio `env.wasm.wasmPaths` y
 * por eso la app funciona sin configurar nada—, así que el `.wasm` de 26 MB
 * que Vite emite por el `new URL(...)` del código de ORT **nunca se pide**.
 * Lo quitamos del bundle para no subirlo a Pages ni embeberlo en el
 * instalador de escritorio.
 */
function dropUnusedOrtWasm(): Plugin {
  return {
    name: "drop-unused-ort-wasm",
    generateBundle(_options, bundle) {
      for (const name of Object.keys(bundle)) {
        if (name.includes("ort-wasm") && name.endsWith(".wasm")) delete bundle[name];
      }
    },
  };
}

export default defineConfig({
  // Rutas relativas: el build funciona en local y bajo cualquier subcarpeta
  // (por ejemplo GitHub Pages en /minutasai-scaffol/).
  base: "./",
  plugins: [
    react(),
    dropUnusedOrtWasm(),
    // PWA: la app queda en caché para abrirse sin conexión y se puede
    // instalar en el escritorio o el móvil como una aplicación más.
    VitePWA({
      // Con autoUpdate el service worker se actualiza solo; la recarga la
      // posponemos desde main.tsx para no interrumpir una grabación.
      registerType: "autoUpdate",
      // El registro lo hacemos nosotros con `virtual:pwa-register` (main.tsx).
      injectRegister: false,
      // GitHub Pages sirve `.json` con el MIME correcto; con `.webmanifest`
      // el manifiesto a veces llega como octet-stream y el navegador lo rechaza.
      manifestFilename: "manifest.json",
      manifest: {
        name: "MinutasAI — graba, transcribe y redacta minutas",
        short_name: "MinutasAI",
        description:
          "Graba la reunión, transcribe el audio con Whisper en tu propio equipo y redacta la minuta.",
        lang: "es",
        // Relativos: la PWA funciona igual bajo una subcarpeta de GitHub Pages.
        start_url: "./",
        scope: "./",
        display: "standalone",
        theme_color: "#0e7c7b",
        background_color: "#f2f4f5",
        icons: [
          { src: "icons/icon-192.png", sizes: "192x192", type: "image/png" },
          { src: "icons/icon-512.png", sizes: "512x512", type: "image/png" },
          {
            src: "icons/icon-maskable-512.png",
            sizes: "512x512",
            type: "image/png",
            purpose: "maskable",
          },
        ],
      },
      workbox: {
        // Todo el bundle de la app (JS, CSS, HTML, iconos y manifiesto).
        // Los modelos de Whisper NO se pre-cachean aquí: los descarga
        // transformers.js a su propia caché la primera vez que se usan.
        globPatterns: ["**/*.{js,css,html,json,png,ico,svg,woff2}"],
        navigateFallback: "index.html",
        // El motor WebAssembly de ONNX (`.mjs` + `.wasm`, ~26 MB) llega de
        // jsdelivr en la primera transcripción: lo guardamos en caché para
        // poder transcribir también sin conexión. Las URLs llevan el número
        // de versión, así que servirlas desde caché es siempre seguro.
        runtimeCaching: [
          {
            urlPattern: ({ url }) =>
              url.hostname === "cdn.jsdelivr.net" || url.pathname.endsWith(".wasm"),
            handler: "CacheFirst",
            options: {
              cacheName: "minutasai-runtime",
              expiration: { maxEntries: 8, maxAgeSeconds: 60 * 60 * 24 * 365 },
            },
          },
        ],
      },
    }),
  ],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    // Evita EBUSY: cargo copia el sidecar ffmpeg en target/debug mientras vite lo observa
    watch: { ignored: ["**/src-tauri/**"] },
  },
});
