/**
 * Transcripción local con Whisper en el navegador (WebAssembly/WebGPU).
 *
 * Usa `@huggingface/transformers` (Whisper de Hugging Face compilado a
 * ONNX): el modelo se descarga una vez, queda en la caché del navegador y
 * después todo el trabajo ocurre en el propio equipo — sin servidores y
 * sin que el audio salga de la máquina, igual que la app de escritorio.
 *
 * Si hay GPU (WebGPU) se usa; si no —o si falla— se cae a WASM, que
 * funciona en cualquier navegador aunque sea más lento.
 */
import { emit } from "../demo";
import { SAMPLE_RATE } from "./wav";

export type WebModel = { id: string; label: string; repo: string; bytes: number };

/** Mismos identificadores y etiquetas que `asr.rs` (escritorio) y demo.ts. */
export const WEB_MODELS: WebModel[] = [
  { id: "tiny", label: "Tiny: el más rápido, menos preciso", repo: "onnx-community/whisper-tiny", bytes: 77_700_000 },
  { id: "base", label: "Base: rápido", repo: "onnx-community/whisper-base", bytes: 148_000_000 },
  { id: "small", label: "Small: equilibrio recomendado", repo: "onnx-community/whisper-small", bytes: 488_000_000 },
  {
    id: "large-v3-turbo",
    label: "Large v3 turbo (q5): mejor calidad, más lento",
    repo: "onnx-community/whisper-large-v3-turbo",
    bytes: 576_000_000,
  },
];

export type Segment = { start_ms: number; end_ms: number; text: string };
export type AsrResult = { text: string; segments: Segment[] };

type Chunk = { timestamp?: [number, number | null]; text?: string };
type AsrOutput = { text?: string; chunks?: Chunk[] };
type Transcriber = (audio: Float32Array, options: Record<string, unknown>) => Promise<AsrOutput>;

const INSTALLED_KEY = "minutasai.web.models";
const pipelines = new Map<string, Transcriber>();

export function installedModels(): string[] {
  try {
    const raw = localStorage.getItem(INSTALLED_KEY);
    const list: unknown = raw ? JSON.parse(raw) : [];
    return Array.isArray(list) ? list.filter((x): x is string => typeof x === "string") : [];
  } catch {
    return [];
  }
}

function markInstalled(id: string): void {
  const list = installedModels();
  if (!list.includes(id)) {
    try {
      localStorage.setItem(INSTALLED_KEY, JSON.stringify([...list, id]));
    } catch {
      /* modo privado: la próxima vez se volverá a comprobar */
    }
  }
}

/** Progreso de descarga → evento `model-progress` (mismo formato que Rust). */
function progressListener(id: string): (p: Record<string, unknown>) => void {
  const files = new Map<string, { loaded: number; total: number }>();
  const report = () => {
    let loaded = 0;
    let total = 0;
    for (const f of files.values()) {
      loaded += f.loaded;
      total += f.total;
    }
    if (total > 0) emit("model-progress", { id, downloaded: loaded, total });
  };
  return (p) => {
    const file = typeof p?.file === "string" ? p.file : null;
    const total = typeof p?.total === "number" ? p.total : null;
    if (!file || total === null) return;
    const loaded = typeof p.loaded === "number" ? p.loaded : 0;
    if (p.status === "done") files.set(file, { loaded: total, total });
    else files.set(file, { loaded, total });
    report();
  };
}

/**
 * Elige el motor: GPU si el navegador la tiene, WASM en caso contrario.
 * Receta probada con los modelos `onnx-community/whisper-*`.
 */
async function pickDevice(): Promise<{ device: "webgpu" | "wasm"; dtype: unknown }> {
  try {
    const nav = navigator as Navigator & {
      gpu?: { requestAdapter(): Promise<unknown> };
    };
    if (nav.gpu && (await nav.gpu.requestAdapter())) {
      return { device: "webgpu", dtype: { encoder_model: "fp32", decoder_model_merged: "q4" } };
    }
  } catch {
    /* sin GPU utilizable: seguimos con WASM */
  }
  return { device: "wasm", dtype: "q8" };
}

/** Descarga (si hace falta) y devuelve el pipeline del modelo pedido. */
export async function loadPipeline(id: string): Promise<Transcriber> {
  const cached = pipelines.get(id);
  if (cached) return cached;
  const model = WEB_MODELS.find((m) => m.id === id);
  if (!model) throw new Error(`model_not_downloaded: ${id}`);

  const { pipeline, env } = await import("@huggingface/transformers");
  env.allowLocalModels = false;
  env.useBrowserCache = true; // el modelo descargado no se vuelve a bajar

  const progress = progressListener(id);
  const { device, dtype } = await pickDevice();
  const options = { device, dtype, progress_callback: progress };
  let transcriber: Transcriber;
  try {
    transcriber = (await pipeline(
      "automatic-speech-recognition",
      model.repo,
      options as never,
    )) as Transcriber;
  } catch (e) {
    if (device !== "webgpu") throw e;
    // La ruta WebGPU no funcionó (adaptador, shader, dtype): WASM lo hace.
    transcriber = (await pipeline("automatic-speech-recognition", model.repo, {
      device: "wasm",
      dtype: "q8",
      progress_callback: progress,
    } as never)) as Transcriber;
  }
  pipelines.set(id, transcriber);
  return transcriber;
}

/** Precarga el modelo (descarga con progreso) y lo marca como instalado. */
export async function downloadModel(id: string): Promise<null> {
  await loadPipeline(id);
  markInstalled(id);
  return null;
}

export function cancelledError(): Error {
  return new Error("transcription_cancelled: ");
}

/**
 * Transcribe un Float32 mono a 16 kHz. Emite `transcribe-progress` con el
 * número estimado de bloques de 30 s (transformers.js no expone progreso
 * por bloque, así que el avance es por fases: 0 → 100 %).
 */
export async function transcribe(
  id: string,
  audio: Float32Array,
  language: string,
  cancelled: () => boolean,
): Promise<AsrResult> {
  const transcriber = await loadPipeline(id);
  if (cancelled()) throw cancelledError();

  const total = Math.max(1, Math.ceil(audio.length / SAMPLE_RATE / 30));
  emit("transcribe-progress", { done: 0, total });

  const options: Record<string, unknown> = {
    return_timestamps: true,
    chunk_length_s: 30,
    stride_length_s: 5,
    task: "transcribe",
  };
  if (language && language !== "auto") options.language = language;

  const out = await transcriber(audio, options);
  if (cancelled()) throw cancelledError();
  emit("transcribe-progress", { done: total, total });

  const chunks = Array.isArray(out?.chunks) ? out.chunks : [];
  const segments: Segment[] = chunks
    .map((c) => {
      const start = Number(c.timestamp?.[0] ?? 0);
      const rawEnd = c.timestamp?.[1];
      const end = typeof rawEnd === "number" && rawEnd > start ? rawEnd : start;
      return {
        start_ms: Math.round(start * 1000),
        end_ms: Math.round(end * 1000),
        text: String(c.text ?? "").trim(),
      };
    })
    .filter((s) => s.text.length > 0);

  const text = String(out?.text ?? "").trim();
  return { text: text || segments.map((s) => s.text).join(" "), segments };
}
