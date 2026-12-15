/**
 * Fachada única para hablar con el "backend" de la app.
 *
 * En escritorio (Tauri) todo va a Rust. En un navegador (versión web en
 * GitHub Pages) se usa `web/`, que implementa los mismos comandos con APIs de
 * navegador: grabación real, IndexedDB y Whisper en WebAssembly. Solo en
 * navegadores sin APIs de audio (muy antiguos, o servidos por HTTP) se cae a
 * `demo.ts`, la simulación de datos de ejemplo.
 */
import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { listen as tauriListen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open as tauriOpen, save as tauriSave } from "@tauri-apps/plugin-dialog";
import * as demo from "./demo";
import * as web from "./web";

/**
 * `true` cuando la app corre en un navegador (versión web) y `false`
 * dentro de la app de escritorio. Tauri inyecta `__TAURI_INTERNALS__`
 * antes de que cargue el bundle.
 */
export const isDemo = typeof window !== "undefined" && !("__TAURI_INTERNALS__" in window);

/**
 * `true` cuando la app corre en un navegador con las APIs de audio necesarias
 * para grabar de verdad (versión web/PWA) y `false` dentro de la app de
 * escritorio o en un navegador tan antiguo (o por HTTP) que no las tiene, en
 * el que se cae a la demo simulada.
 */
export const isWebApp =
  isDemo &&
  typeof window !== "undefined" &&
  typeof window.AudioContext !== "undefined" &&
  !!navigator.mediaDevices?.getUserMedia;

export function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (isDemo) {
    const impl = isWebApp ? web.handle : demo.handle;
    return impl(cmd, args ?? {}) as Promise<T>;
  }
  return tauriInvoke<T>(cmd, args);
}

export function listen<T>(
  event: string,
  cb: (ev: { payload: T }) => void,
): Promise<() => void> {
  if (isDemo) return Promise.resolve(demo.listen(event, cb as (ev: { payload: unknown }) => void));
  return tauriListen<T>(event, cb);
}

type DialogFilter = { name: string; extensions: string[] };

export function open(options?: { multiple?: boolean; filters?: DialogFilter[] }): Promise<string | null | string[]> {
  if (isDemo) return isWebApp ? web.pickFile(options) : demo.pickFile(options);
  return tauriOpen(options);
}

export function save(options?: { defaultPath?: string; filters?: DialogFilter[] }): Promise<string | null> {
  if (isDemo) return isWebApp ? web.saveDialog(options?.defaultPath) : demo.saveDialog(options?.defaultPath);
  return tauriSave(options);
}

/** Rutas de los archivos soltados sobre la ventana. */
export function onDragDrop(cb: (paths: string[]) => void): Promise<() => void> {
  if (isDemo) return isWebApp ? web.onDragDrop(cb) : demo.onDragDrop(cb);
  return getCurrentWindow()
    .onDragDropEvent((ev) => {
      if (ev.payload.type === "drop") cb(ev.payload.paths);
    })
    .then((unlisten) => unlisten);
}
