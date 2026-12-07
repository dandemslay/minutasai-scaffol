/**
 * Fachada única para hablar con el "backend" de la app.
 *
 * En escritorio (Tauri) todo va a Rust. En un navegador (demo en GitHub
 * Pages) no hay runtime de Tauri, así que se usa `demo.ts`, que simula los
 * mismos comandos. El resto del código no nota la diferencia.
 */
import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { listen as tauriListen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open as tauriOpen, save as tauriSave } from "@tauri-apps/plugin-dialog";
import * as demo from "./demo";

/**
 * `true` cuando la app corre en un navegador (versión demo) y `false` dentro
 * de la app de escritorio. Tauri inyecta `__TAURI_INTERNALS__` antes de que
 * cargue el bundle.
 */
export const isDemo = typeof window !== "undefined" && !("__TAURI_INTERNALS__" in window);

export function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (isDemo) return demo.handle(cmd, args ?? {}) as Promise<T>;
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
  if (isDemo) return demo.pickFile(options);
  return tauriOpen(options);
}

export function save(options?: { defaultPath?: string; filters?: DialogFilter[] }): Promise<string | null> {
  if (isDemo) return demo.saveDialog(options?.defaultPath);
  return tauriSave(options);
}

/** Rutas de los archivos soltados sobre la ventana. */
export function onDragDrop(cb: (paths: string[]) => void): Promise<() => void> {
  if (isDemo) return demo.onDragDrop(cb);
  return getCurrentWindow()
    .onDragDropEvent((ev) => {
      if (ev.payload.type === "drop") cb(ev.payload.paths);
    })
    .then((unlisten) => unlisten);
}
