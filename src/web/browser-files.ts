/**
 * Selector de archivos y arrastrar-y-soltar para la versión web.
 *
 * A diferencia de la app de escritorio (que pasa rutas), aquí lo que llega
 * es un nombre: el `File` real se guarda en `pickedFiles` para poder leerlo
 * cuando la interfaz pida transcribirlo o importarlo como rol.
 */

/** Nombre → fichero elegido (selector, arrastre o minuta importada). */
export const pickedFiles = new Map<string, File>();

export function rememberFiles(files: File[]): string[] {
  for (const file of files) pickedFiles.set(file.name, file);
  return files.map((f) => f.name);
}

export function pickFile(options?: {
  multiple?: boolean;
  filters?: { extensions: string[] }[];
}): Promise<string | null | string[]> {
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    if (options?.multiple) input.multiple = true;
    const extensions = options?.filters?.[0]?.extensions;
    if (extensions) input.accept = extensions.map((e) => `.${e}`).join(",");
    input.onchange = () => {
      const files = Array.from(input.files ?? []);
      if (files.length === 0) {
        resolve(null);
        return;
      }
      const names = rememberFiles(files);
      resolve(options?.multiple ? names : names[0]);
    };
    input.click();
  });
}

/** El navegador no tiene diálogo "Guardar como": la descarga usa el nombre. */
export function saveDialog(defaultPath?: string): Promise<string | null> {
  return Promise.resolve(defaultPath ?? "minuta.md");
}

export function onDragDrop(cb: (paths: string[]) => void): Promise<() => void> {
  const over = (e: DragEvent) => e.preventDefault();
  const drop = (e: DragEvent) => {
    e.preventDefault();
    const files = Array.from(e.dataTransfer?.files ?? []);
    if (files.length === 0) return;
    const names = rememberFiles(files);
    cb(names);
  };
  window.addEventListener("dragover", over);
  window.addEventListener("drop", drop);
  return Promise.resolve(() => {
    window.removeEventListener("dragover", over);
    window.removeEventListener("drop", drop);
  });
}
