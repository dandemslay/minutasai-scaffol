/**
 * Backend real de la versión web (PWA).
 *
 * Implementa los mismos comandos que `lib.rs` en Rust, pero con APIs de
 * navegador:
 *
 * - grabación → `getDisplayMedia` (audio del sistema) + `getUserMedia`
 *   (micrófono), mezclados a WAV 16 kHz mono ([recorder.ts](recorder.ts));
 * - almacenamiento → IndexedDB ([db.ts](db.ts));
 * - transcripción → Whisper de Hugging Face en WebAssembly/WebGPU
 *   ([asr.ts](asr.ts)) o la API en la nube elegida en Ajustes;
 * - minutas → API del proveedor configurado;
 * - exportación MD/PDF/DOCX → [exporters.ts](exporters.ts).
 *
 * Lo que en el navegador ya es operación real sobre `localStorage`
 * (ajustes, tokens, idioma y roles) se reutiliza de `demo.ts`: ahí no hay
 * nada simulado, solo el mismo almacén que usaría una app web normal.
 */
import * as demo from "../demo";
import { emit, sentences } from "../demo";
import { exportMinutes } from "./exporters";
import * as asr from "./asr";
import * as db from "./db";
import { pickedFiles } from "./browser-files";
import { WebRecorder, listInputDevices } from "./recorder";
import { decodeAudio } from "./wav";

export { pickFile, saveDialog, onDragDrop } from "./browser-files";

// ---------------------------------------------------------------------------
// Grabación
// ---------------------------------------------------------------------------

const recorder = new WebRecorder({
  level: (value) => emit("audio-level", value),
  error: (code, detail) => emit("recording-error", detail ? `${code}: ${detail}` : `${code}: `),
});

let currentPath = "";

function recordingName(at: number): string {
  const when = new Date(at * 1000).toLocaleString();
  return lang() === "en" ? `Recording ${when}` : `Grabación ${when}`;
}

function lang(): "es" | "en" {
  try {
    return localStorage.getItem("minutasai.lang") === "en" ? "en" : "es";
  } catch {
    return "es";
  }
}

async function startRecording(args: Record<string, any>): Promise<string> {
  // La interfaz envía los argumentos en camelCase (así los recibe Tauri en
  // escritorio): `withMic` / `micDevice`.
  const withMic = Boolean(args.withMic);
  const micDevice = args.micDevice ? String(args.micDevice) : null;
  currentPath = recorder.path;
  try {
    await recorder.start({ withMic, micDevice });
  } catch (e) {
    currentPath = "";
    throw e;
  }
  return currentPath;
}

async function stopRecording(): Promise<string> {
  const { blob, durationMs } = await recorder.stop();
  const created = Math.floor(Date.now() / 1000);
  const existing = await db.listRecordings();
  let id = created;
  while (existing.some((r) => r.id === id)) id += 1;
  const meta: db.Recording = {
    id,
    name: recordingName(created),
    path: currentPath || `grabacion-${id}.wav`,
    duration_ms: durationMs,
    created_at: created,
  };
  currentPath = "";
  await db.saveRecording(meta, blob);
  return meta.path;
}

// ---------------------------------------------------------------------------
// Historial y búsqueda
// ---------------------------------------------------------------------------

async function search(query: string) {
  const q = query.trim().toLowerCase();
  if (!q) return [];
  const recordings = await db.listRecordings();
  const transcripts = await db.listTranscripts();
  const byPath = new Map(transcripts.map((t) => [t.path, t]));
  const out: (db.Recording & { excerpt: string; transcript_path: string })[] = [];
  for (const r of recordings) {
    const stored = byPath.get(r.path);
    const text = stored?.text ?? "";
    const inName = r.name.toLowerCase().includes(q);
    const idx = text.toLowerCase().indexOf(q);
    if (!inName && idx < 0) continue;
    let excerpt = "";
    if (idx >= 0) {
      const start = Math.max(0, idx - 50);
      const end = Math.min(text.length, idx + q.length + 70);
      excerpt = `${start > 0 ? "…" : ""}${text.slice(start, end).trim()}${end < text.length ? "…" : ""}`;
    }
    out.push({
      ...r,
      excerpt,
      transcript_path: stored?.txt_path ?? `transcripts/${r.id}.txt`,
    });
  }
  return out;
}

async function deleteRecordingById(id: number): Promise<null> {
  const rec = await db.findRecording(id);
  if (rec) await db.deleteRecording(rec.path);
  return null;
}

// ---------------------------------------------------------------------------
// Transcripción
// ---------------------------------------------------------------------------

async function audioBlob(path: string): Promise<Blob> {
  const stored = await db.getAudio(path);
  if (stored) return stored;
  const file = pickedFiles.get(path);
  if (file) return file;
  throw new Error(`invalid_audio_format: ${path}`);
}

/**
 * Guarda la transcripción (para que aparezca en la búsqueda) y devuelve la
 * forma que espera la interfaz. Los `*_path` son virtuales: en el navegador
 * no hay discos, solo descargas.
 */
async function finalize(
  audioPath: string,
  text: string,
  segments: db.Segment[],
): Promise<db.StoredTranscript> {
  const base = audioPath.split(/[\\/]/).pop()?.replace(/\.[^.]+$/, "") || "transcripcion";
  const txt_path = `transcripts/${base}.txt`;
  const srt_path = `transcripts/${base}.srt`;
  const recordings = await db.listRecordings();
  if (recordings.some((r) => r.path === audioPath)) {
    await db.saveTranscript({ path: audioPath, text, segments, txt_path, srt_path });
  }
  return { path: audioPath, text, segments, txt_path, srt_path };
}

let cancelRequested = false;
let rejectPending: ((e: Error) => void) | null = null;

async function transcribeLocal(args: Record<string, any>): Promise<db.StoredTranscript> {
  cancelRequested = false;
  const audioPath = String(args.audioPath ?? "");
  const model = String(args.model ?? "small");
  const language = String(args.language ?? "auto");

  const blob = await audioBlob(audioPath);
  const samples = await decodeAudio(blob);

  const work = asr.transcribe(model, samples, language, () => cancelRequested);
  const cancelled = new Promise<never>((_, reject) => {
    rejectPending = reject;
  });
  try {
    // La cancelación rechaza al instante; el cálculo sigue en segundo
    // plano y su resultado (o su fallo) se descarta.
    const out = await Promise.race([work, cancelled]);
    return await finalize(audioPath, out.text, out.segments);
  } finally {
    rejectPending = null;
  }
}

const CLOUD_ENGINES: Record<string, { url: string; model: string }> = {
  groq: { url: "https://api.groq.com/openai/v1/audio/transcriptions", model: "whisper-large-v3-turbo" },
  openai: { url: "https://api.openai.com/v1/audio/transcriptions", model: "whisper-1" },
  huggingface: {
    url: "https://router.huggingface.co/hf-inference/models/openai/whisper-large-v3",
    model: "",
  },
};

async function transcribeCloud(args: Record<string, any>): Promise<db.StoredTranscript> {
  const engine = String(args.engine ?? "");
  const language = String(args.language ?? "auto");
  const audioPath = String(args.audioPath ?? "");
  const endpoint = CLOUD_ENGINES[engine];
  if (!endpoint) throw new Error(`provider_error: motor desconocido (${engine})`);
  const token = tokenFor(engine);
  if (!token) throw new Error("missing_token: ");

  const blob = await audioBlob(audioPath);
  const form = new FormData();
  form.append("file", blob, "audio.wav");
  if (endpoint.model) form.append("model", endpoint.model);
  if (language !== "auto") form.append("language", language);
  // Los endpoints OpenAI/Groq devuelven también los tiempos de cada frase.
  if (engine !== "huggingface") form.append("response_format", "verbose_json");

  let res: Response;
  try {
    res = await fetch(endpoint.url, {
      method: "POST",
      headers: { authorization: `Bearer ${token}` },
      body: form,
    });
  } catch (e) {
    // Casi siempre CORS: el proveedor no permite llamadas desde navegador.
    throw new Error(`provider_error: ${e instanceof Error ? e.message : String(e)}`);
  }
  if (!res.ok) {
    const body = await res.text().catch(() => "");
    const message = /"message"\s*:\s*"([^"]+)"/.exec(body)?.[1] ?? `${res.status}`;
    throw new Error(`provider_error: ${message}`);
  }
  const data = (await res.json().catch(() => ({}))) as Record<string, any>;
  const text = String(data?.text ?? "").trim();
  if (!text) throw new Error("empty_transcript: ");

  const rawSegments: any[] = Array.isArray(data?.segments) ? data.segments : [];
  const segments: db.Segment[] =
    rawSegments.length > 0
      ? rawSegments
          .map((s) => ({
            start_ms: Math.round(Number(s.start) * 1000),
            end_ms: Math.round(Number(s.end) * 1000),
            text: String(s.text ?? "").trim(),
          }))
          .filter((s) => s.text)
      : sentences(text).map((s, i) => ({
          start_ms: i * 5_000,
          end_ms: i * 5_000 + 4_500,
          text: s,
        }));

  return finalize(audioPath, text, segments);
}

// ---------------------------------------------------------------------------
// Tokens de los proveedores
// ---------------------------------------------------------------------------

/**
 * Tokens reales de los proveedores en la nube.
 *
 * `demo.ts` solo guarda un booleano (la demo nunca llamaba a una API); aquí
 * hace falta la clave de verdad para hablar con Groq/OpenAI/Hugging Face, así
 * que se guarda en el propio navegador, igual que haría cualquier web.
 */
const TOKENS_KEY = "minutasai.web.tokens";

function loadTokens(): Record<string, string> {
  try {
    const raw = localStorage.getItem(TOKENS_KEY);
    const value: unknown = raw ? JSON.parse(raw) : {};
    return value && typeof value === "object" ? (value as Record<string, string>) : {};
  } catch {
    return {};
  }
}

function storeToken(provider: string, token: string): void {
  const tokens = loadTokens();
  if (token) tokens[provider] = token;
  else delete tokens[provider];
  try {
    localStorage.setItem(TOKENS_KEY, JSON.stringify(tokens));
  } catch {
    /* almacenamiento lleno o bloqueado: el error se verá al usar el token */
  }
}

function tokenFor(provider: string): string | null {
  const token = loadTokens()[provider];
  return token ? token : null;
}

// ---------------------------------------------------------------------------
// Minutas (API del proveedor configurado en Ajustes)
// ---------------------------------------------------------------------------

async function generateMinutes(args: Record<string, any>): Promise<string> {
  const transcript = String(args.transcript ?? "");
  const rolePrompt = String(args.rolePrompt ?? "");
  const provider = String(args.provider ?? "");
  const baseUrl = String(args.baseUrl ?? "").replace(/\/+$/, "");
  const model = String(args.model ?? "");
  const language = String(args.lang ?? "es");

  if (!transcript.trim()) throw new Error("empty_transcript: ");
  const token = tokenFor(provider);
  if (!token) throw new Error("missing_token: ");

  emit("minutes-progress", { done: 0, total: 2 });
  let response: Response;
  try {
    response = await fetch(`${baseUrl}/chat/completions`, {
      method: "POST",
      headers: { "content-type": "application/json", authorization: `Bearer ${token}` },
      body: JSON.stringify({
        model,
        temperature: 0.2,
        messages: [
          {
            role: "system",
            content: `${rolePrompt}\n\n${language === "en" ? "Answer in English." : "Responde en español."}`,
          },
          { role: "user", content: `Transcripción de la reunión:\n\n${transcript}` },
        ],
      }),
    });
  } catch (e) {
    throw new Error(`provider_error: ${e instanceof Error ? e.message : String(e)}`);
  }
  emit("minutes-progress", { done: 1, total: 2 });
  if (!response.ok) {
    const body = await response.text().catch(() => "");
    const message = /"message"\s*:\s*"([^"]+)"/.exec(body)?.[1] ?? `${response.status}`;
    throw new Error(`provider_error: ${message}`);
  }
  const data = (await response.json().catch(() => ({}))) as Record<string, any>;
  const content = String(data?.choices?.[0]?.message?.content ?? "").trim();
  emit("minutes-progress", { done: 2, total: 2 });
  if (!content) throw new Error("provider_no_content: ");
  return content;
}

// ---------------------------------------------------------------------------
// Despacho (la misma lista de comandos que expone lib.rs)
// ---------------------------------------------------------------------------

export async function handle(cmd: string, args: Record<string, any>): Promise<unknown> {
  switch (cmd) {
    case "list_recordings":
      return db.listRecordings();
    case "search_recordings":
      return search(String(args.query ?? ""));
    case "delete_recording":
      return deleteRecordingById(Number(args.id));
    case "start_recording":
      return startRecording(args);
    case "stop_recording":
      return stopRecording();
    case "list_input_devices":
      return listInputDevices();

    case "list_models":
      return asr.WEB_MODELS.map((m) => ({
        id: m.id,
        label: m.label,
        installed: asr.installedModels().includes(m.id),
      }));
    case "download_model":
      return asr.downloadModel(String(args.id));
    case "prepare_audio": {
      const input = String(args.input ?? "");
      if ((await db.getAudio(input)) || pickedFiles.has(input)) return input;
      throw new Error(`invalid_audio_format: ${input}`);
    }
    case "transcribe":
      return transcribeLocal(args);
    case "transcribe_api":
      return transcribeCloud(args);
    case "cancel_transcription": {
      cancelRequested = true;
      rejectPending?.(new Error("transcription_cancelled: "));
      return null;
    }

    case "generate_minutes":
      return generateMinutes(args);
    case "export_minutes":
      return exportMinutes(String(args.path ?? ""), String(args.content ?? ""));

    // El selector de archivos y el arrastre guardan el File para poder
    // leerlo después (transcripción, roles importados).
    case "import_role": {
      const path = String(args.path ?? "");
      const stem = path.replace(/\.[^.]+$/, "") || "rol";
      const file = pickedFiles.get(path);
      const content = file
        ? await file.text()
        : `---\nid: ${stem}\nnombre: ${stem}\n---\nDescribe aquí las instrucciones del rol.\n`;
      return demo.handle("save_role", { file: stem, content });
    }

    // Ajustes, idioma y roles: en el navegador son operaciones reales sobre
    // localStorage (demo.ts) y se reutilizan tal cual. Los tokens, en cambio,
    // los guarda esta versión: sin la clave no se puede llamar a la API.
    case "has_token":
      return tokenFor(String(args.provider)) !== null;
    case "save_token":
      storeToken(String(args.provider), String(args.token ?? ""));
      return null;
    case "delete_token":
      storeToken(String(args.provider), "");
      return null;
    case "get_settings":
    case "save_settings":
    case "get_lang":
    case "set_lang":
    case "list_roles":
    case "save_role":
      return demo.handle(cmd, args);

    default:
      throw new Error(`unknown_command: ${cmd}`);
  }
}
