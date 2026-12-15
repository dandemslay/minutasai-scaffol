/**
 * Almacenamiento persistente de la versión web (IndexedDB).
 *
 * Las grabaciones son WAV de varios megas: no caben en `localStorage`, así
 * que van a IndexedDB en tres almacenes:
 *
 * - `recordings`: metadatos (nombre, duración…) con `path` como clave;
 * - `audio`: el WAV como `Blob`, también por `path`;
 * - `transcripts`: texto y segmentos por `path` de grabación (para buscar
 *   en el historial sin cargar los audios).
 */

export type Recording = {
  id: number;
  name: string;
  path: string;
  duration_ms: number;
  created_at: number;
};

export type Segment = { start_ms: number; end_ms: number; text: string };

export type StoredTranscript = {
  /** `path` de la grabación a la que pertenece. */
  path: string;
  text: string;
  segments: Segment[];
  txt_path: string;
  srt_path: string;
};

const DB_NAME = "minutasai-web";
const DB_VERSION = 1;

let connection: Promise<IDBDatabase> | null = null;

function db(): Promise<IDBDatabase> {
  if (!connection) {
    connection = new Promise((resolve, reject) => {
      const req = indexedDB.open(DB_NAME, DB_VERSION);
      req.onupgradeneeded = () => {
        const d = req.result;
        if (!d.objectStoreNames.contains("recordings")) {
          d.createObjectStore("recordings", { keyPath: "path" });
        }
        if (!d.objectStoreNames.contains("audio")) d.createObjectStore("audio", { keyPath: "path" });
        if (!d.objectStoreNames.contains("transcripts")) {
          d.createObjectStore("transcripts", { keyPath: "path" });
        }
      };
      req.onsuccess = () => resolve(req.result);
      req.onerror = () => reject(req.error);
    });
  }
  return connection;
}

/** Ejecuta una operación simple (una petición) sobre un almacén. */
function request<T>(
  store: string,
  mode: IDBTransactionMode,
  fn: (s: IDBObjectStore) => IDBRequest,
): Promise<T> {
  return db().then(
    (d) =>
      new Promise<T>((resolve, reject) => {
        const tx = d.transaction(store, mode);
        const req = fn(tx.objectStore(store));
        req.onsuccess = () => resolve(req.result as T);
        req.onerror = () => reject(req.error);
      }),
  );
}

/** Guarda metadatos y audio en una sola transacción (nada a medias). */
export async function saveRecording(meta: Recording, blob: Blob): Promise<void> {
  const d = await db();
  await new Promise<void>((resolve, reject) => {
    const tx = d.transaction(["recordings", "audio"], "readwrite");
    tx.objectStore("recordings").put(meta);
    tx.objectStore("audio").put({ path: meta.path, blob });
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error);
    tx.onabort = () => reject(tx.error);
  });
}

export async function listRecordings(): Promise<Recording[]> {
  const all = await request<Recording[]>("recordings", "readonly", (s) => s.getAll());
  return all.sort((a, b) => b.created_at - a.created_at);
}

export async function findRecording(id: number): Promise<Recording | undefined> {
  const all = await listRecordings();
  return all.find((r) => r.id === id);
}

export async function getAudio(path: string): Promise<Blob | undefined> {
  const row = await request<{ path: string; blob: Blob } | undefined>("audio", "readonly", (s) =>
    s.get(path),
  );
  return row?.blob;
}

/** Borra metadatos, audio y transcripción de una grabación. */
export async function deleteRecording(path: string): Promise<void> {
  const d = await db();
  await new Promise<void>((resolve, reject) => {
    const tx = d.transaction(["recordings", "audio", "transcripts"], "readwrite");
    tx.objectStore("recordings").delete(path);
    tx.objectStore("audio").delete(path);
    tx.objectStore("transcripts").delete(path);
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error);
  });
}

export async function saveTranscript(t: StoredTranscript): Promise<void> {
  await request("transcripts", "readwrite", (s) => s.put(t));
}

export async function listTranscripts(): Promise<StoredTranscript[]> {
  return request<StoredTranscript[]>("transcripts", "readonly", (s) => s.getAll());
}
