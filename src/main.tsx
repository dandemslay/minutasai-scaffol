/// <reference types="vite-plugin-pwa/vanillajs" />
import React from "react";
import ReactDOM from "react-dom/client";
import { registerSW } from "virtual:pwa-register";
import App from "./App";
import { isDemo } from "./backend";
import { isRecordingActive } from "./web/recorder";
import "./styles.css";

// Service worker (solo en la versión web y solo en el build: en desarrollo el
// módulo es un no-op). Deja la app cacheada para abrirla sin conexión; cuando
// sale una versión nueva la recarga la posponemos si hay una grabación en
// curso, para no perder el audio a mitad de la reunión. En la app de
// escritorio no registramos nada: ahí los archivos los sirve Tauri.
if (isDemo) {
  registerSW({
    immediate: true,
    onNeedReload: () => {
      const reloadWhenIdle = () => {
        if (isRecordingActive()) {
          window.setTimeout(reloadWhenIdle, 5000);
          return;
        }
        window.location.reload();
      };
      reloadWhenIdle();
    },
  });
}

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
