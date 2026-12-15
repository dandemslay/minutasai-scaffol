/**
 * Backend de demostración para la versión web (GitHub Pages).
 *
 * La app de escritorio habla con Rust mediante `invoke`. En un navegador no
 * hay backend, así que este módulo implementa los mismos comandos con datos
 * de ejemplo: la interfaz completa es navegable (grabar, transcribir,
 * minutas, ajustes, historial, roles e idioma) pero el audio y la
 * transcripción son simulados y ningún archivo del usuario sale del
 * navegador.
 *
 * El resto de la app (App.tsx, i18n) no distingue ambos mundos: la única
 * diferencia está en `backend.ts`, que elige entre este módulo y la API real
 * de Tauri según haya o no un runtime de Tauri.
 */
import pmRole from "../roles/pm.md?raw";
import techLeadRole from "../roles/tech-lead.md?raw";
import qaRole from "../roles/qa.md?raw";
import ejecutivoRole from "../roles/ejecutivo.md?raw";

type Recording = {
  id: number;
  name: string;
  path: string;
  duration_ms: number;
  created_at: number;
};
type Segment = { start_ms: number; end_ms: number; text: string };
type Transcript = { text: string; segments: Segment[]; txt_path: string; srt_path: string };
type Settings = { provider: string; base_url: string; model: string };
type Role = { file: string; id: string; name: string; content: string };
type ModelInfo = { id: string; label: string; installed: boolean };

const KEY = {
  settings: "minutasai.demo.settings",
  history: "minutasai.demo.history",
  transcripts: "minutasai.demo.transcripts",
  roles: "minutasai.demo.roles",
  tokens: "minutasai.demo.tokens",
  models: "minutasai.demo.models",
  /** La misma clave que usa i18n-context: así el idioma sobrevive a recargas. */
  lang: "minutasai.lang",
};

const DEFAULT_SETTINGS: Settings = {
  provider: "groq",
  base_url: "https://api.groq.com/openai/v1",
  model: "llama-3.3-70b-versatile",
};

/** Mismos modelos que `asr.rs`. */
const MODELS: { id: string; label: string; bytes: number }[] = [
  { id: "tiny", label: "Tiny: el más rápido, menos preciso", bytes: 77_700_000 },
  { id: "base", label: "Base: rápido", bytes: 148_000_000 },
  { id: "small", label: "Small: equilibrio recomendado", bytes: 488_000_000 },
  { id: "large-v3-turbo", label: "Large v3 turbo (q5): mejor calidad, más lento", bytes: 576_000_000 },
];

function roleFrom(stem: string, content: string): Role {
  const field = (key: string) =>
    content
      .split("\n")
      .find((l) => l.startsWith(`${key}:`))
      ?.slice(key.length + 1)
      .trim();
  return {
    file: stem,
    id: field("id") ?? stem,
    name: field("nombre") ?? stem,
    content,
  };
}

const DEFAULT_ROLES: Role[] = [
  roleFrom("pm", pmRole),
  roleFrom("tech-lead", techLeadRole),
  roleFrom("qa", qaRole),
  roleFrom("ejecutivo", ejecutivoRole),
];

// ---------------------------------------------------------------------------
// Almacenamiento y eventos
// ---------------------------------------------------------------------------

function load<T>(key: string, fallback: T): T {
  try {
    const raw = localStorage.getItem(key);
    return raw ? (JSON.parse(raw) as T) : fallback;
  } catch {
    return fallback;
  }
}

function store(key: string, value: unknown): void {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    /* modo privado o cuota llena: la demo sigue sin persistir */
  }
}

type Handler = (ev: { payload: unknown }) => void;
const handlers = new Map<string, Set<Handler>>();

export function listen(event: string, cb: Handler): () => void {
  let set = handlers.get(event);
  if (!set) handlers.set(event, (set = new Set()));
  set.add(cb);
  return () => set!.delete(cb);
}

/** Notifica a los suscriptores de `listen` (el bus es compartido con web/). */
export function emit(event: string, payload: unknown): void {
  handlers.get(event)?.forEach((h) => h({ payload }));
}

const sleep = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));

/**
 * Divide en frases por `.` `!` `?` seguidos de espacio (o fin del texto),
 * para no partir números como `0.1.0` ni siglas.
 */
export function sentences(text: string): string[] {
  const out: string[] = [];
  let buf = "";
  for (let i = 0; i < text.length; i += 1) {
    const c = text[i];
    buf += c;
    const next = text[i + 1];
    if ((c === "." || c === "!" || c === "?") && (next === undefined || /\s/.test(next))) {
      out.push(buf.trim());
      buf = "";
      while (i + 1 < text.length && /\s/.test(text[i + 1])) i += 1;
    }
  }
  if (buf.trim()) out.push(buf.trim());
  return out.filter(Boolean);
}

// ---------------------------------------------------------------------------
// Datos de ejemplo
// ---------------------------------------------------------------------------

const DEMO_TRANSCRIPT: Record<"es" | "en", string> = {
  es: "Buenos días, damos inicio a la reunión. Hoy revisamos el estado de MinutasAI: la grabación de audio del sistema y la transcripción con Whisper ya funcionan. El equipo acuerda publicar la versión 0.1.0 una vez pasada la prueba de humo en una VM limpia. Ana se encarga de preparar la prueba antes del viernes y compartir los resultados con el equipo. Queda pendiente validar Windows 10 y distintos dispositivos de salida. Sin más temas, terminamos la reunión.",
  en: "Good morning, the meeting starts now. Today we review the MinutasAI status: system audio recording and Whisper transcription are working. The team agrees to publish version 0.1.0 once the clean VM smoke test passes. Ana will prepare the test before Friday and share the results with the team. Validating Windows 10 and different output devices is still pending. No further topics, we are done.",
};

type Seed = { name: string; durationMs: number; daysAgo: number; transcript: string };

const SEEDS: Seed[] = [
  {
    name: "Reunión de planificación Sprint 24",
    durationMs: 47 * 60_000,
    daysAgo: 2,
    transcript:
      "Reunión de planificación del sprint 24. Revisamos el avance de MinutasAI: la grabación de audio del sistema funciona con cpal y la transcripción con Whisper está estable. Decidimos publicar la versión 0.1.0 antes del viernes. Como acción, Dani prepara el instalador y Ana valida en Windows 11.",
  },
  {
    name: "Daily equipo de plataforma",
    durationMs: 13 * 60_000,
    daysAgo: 5,
    transcript:
      "Daily del equipo de plataforma. Ayer terminamos la búsqueda en el historial y el medidor de nivel en vivo. Hoy toca revisar el cambio de dispositivo de salida durante la grabación. No hay bloqueos. Como acción, probar con dos parlantes distintos.",
  },
];

function seedHistory(): Recording[] {
  const now = Math.floor(Date.now() / 1000);
  const recordings: Recording[] = [];
  const transcripts: Record<string, string> = {};
  SEEDS.forEach((seed, i) => {
    const id = now - seed.daysAgo * 86_400 - i;
    recordings.push({
      id,
      name: seed.name,
      path: `grabacion-${new Date(id * 1000).toISOString().slice(0, 10)}.wav`,
      duration_ms: seed.durationMs,
      created_at: id,
    });
    transcripts[String(id)] = seed.transcript;
  });
  store(KEY.history, recordings);
  store(KEY.transcripts, transcripts);
  return recordings;
}

function history(): Recording[] {
  const stored = load<Recording[] | null>(KEY.history, null);
  if (stored) return stored;
  return seedHistory();
}

function transcripts(): Record<string, string> {
  return load<Record<string, string>>(KEY.transcripts, {});
}

function search(query: string): (Recording & { excerpt: string; transcript_path: string })[] {
  const q = query.trim().toLowerCase();
  if (!q) return [];
  const all = history();
  const map = transcripts();
  const out: (Recording & { excerpt: string; transcript_path: string })[] = [];
  for (const r of all) {
    const text = map[String(r.id)] ?? "";
    const inName = r.name.toLowerCase().includes(q);
    const idx = text.toLowerCase().indexOf(q);
    if (!inName && idx < 0) continue;
    let excerpt = "";
    if (idx >= 0) {
      const start = Math.max(0, idx - 50);
      const end = Math.min(text.length, idx + q.length + 70);
      excerpt = `${start > 0 ? "…" : ""}${text.slice(start, end).trim()}${end < text.length ? "…" : ""}`;
    }
    out.push({ ...r, excerpt, transcript_path: `transcripts/${r.id}.txt` });
  }
  return out;
}

function transcriptFor(lang: string): Transcript {
  const key: "es" | "en" = lang === "en" ? "en" : "es";
  const text = DEMO_TRANSCRIPT[key];
  const segments: Segment[] = sentences(text).map((s, i) => ({
    start_ms: i * 8_000,
    end_ms: i * 8_000 + 7_000,
    text: s,
  }));
  return { text, segments, txt_path: "transcripts/transcripcion-demo.txt", srt_path: "transcripts/transcripcion-demo.srt" };
}

function buildMinutes(text: string, lang: string): string {
  const es = lang !== "en";
  const clean = text.replace(/\s+/g, " ").trim();
  const parts = sentences(clean);
  const lines: string[] = [];
  lines.push(es ? "## Resumen" : "## Summary");
  lines.push(parts.slice(0, 3).join(" ") || (es ? "Sin texto para resumir." : "No text to summarise."));
  const points = parts.slice(3, 7);
  if (points.length > 0) {
    lines.push("");
    lines.push(es ? "## Puntos tratados" : "## Points discussed");
    for (const p of points) lines.push(`- ${p}`);
  }
  lines.push("");
  lines.push(es ? "## Acciones" : "## Actions");
  lines.push(
    es
      ? "- Revisar los acuerdos de la reunión y repartirlos con los participantes\n- Registrar los pendientes en el tablero del equipo\n- Convocar el seguimiento para la próxima semana"
      : "- Review the meeting agreements and share them with the participants\n- Log the pending items on the team board\n- Schedule the follow-up for next week",
  );
  lines.push("");
  lines.push("---");
  lines.push(
    es
      ? "_Minuta de ejemplo generada por la demo web. La app de escritorio usa el modelo de IA que configures en Ajustes._"
      : "_Sample minutes generated by the web demo. The desktop app uses the AI model you configure in Settings._",
  );
  return lines.join("\n");
}

// ---------------------------------------------------------------------------
// Estado de la sesión de demostración
// ---------------------------------------------------------------------------

let recording: { path: string; startedAt: number; timer: number } | null = null;
let cancelRequested = false;
const pickedContent = new Map<string, string>();

function listModels(): ModelInfo[] {
  const installed = load<string[]>(KEY.models, []);
  return MODELS.map((m) => ({ id: m.id, label: m.label, installed: installed.includes(m.id) }));
}

async function downloadModel(id: string): Promise<null> {
  const model = MODELS.find((m) => m.id === id);
  if (!model) throw new Error("model_not_downloaded: ");
  const steps = 20;
  for (let i = 1; i <= steps; i += 1) {
    await sleep(80);
    emit("model-progress", { id, downloaded: Math.round((model.bytes * i) / steps), total: model.bytes });
  }
  const installed = load<string[]>(KEY.models, []);
  if (!installed.includes(id)) store(KEY.models, [...installed, id]);
  return null;
}

async function runTranscription(language: string): Promise<Transcript> {
  cancelRequested = false;
  const total = 4;
  for (let done = 1; done <= total; done += 1) {
    await sleep(450);
    if (cancelRequested) throw new Error("transcription_cancelled: ");
    emit("transcribe-progress", { done, total });
  }
  return transcriptFor(language);
}

function startRecording(): string {
  if (recording) throw new Error("already_recording: ");
  const stamp = new Date().toISOString().slice(0, 19).replace(/[:T]/g, "-");
  const path = `grabacion-demo-${stamp}.wav`;
  recording = {
    path,
    startedAt: Date.now(),
    timer: window.setInterval(() => emit("audio-level", 0.05 + Math.random() * 0.85), 150),
  };
  return path;
}

function stopRecording(): string {
  if (!recording) throw new Error("no_recording: ");
  window.clearInterval(recording.timer);
  const now = Math.floor(Date.now() / 1000);
  const entry: Recording = {
    id: now,
    name: `Grabación demo ${new Date(now * 1000).toLocaleString()}`,
    path: recording.path,
    duration_ms: Date.now() - recording.startedAt,
    created_at: now,
  };
  const all = history();
  all.unshift(entry);
  store(KEY.history, all);
  const map = transcripts();
  map[String(entry.id)] = DEMO_TRANSCRIPT.es;
  store(KEY.transcripts, map);
  const path = recording.path;
  recording = null;
  return path;
}

function listRoles(): Role[] {
  const stored = load<Record<string, Role>>(KEY.roles, {});
  const out: Role[] = DEFAULT_ROLES.map((d) => stored[d.file] ?? d);
  for (const [file, role] of Object.entries(stored)) {
    if (!DEFAULT_ROLES.some((d) => d.file === file)) out.push(role);
  }
  return out.sort((a, b) => a.name.localeCompare(b.name));
}

function safeName(file: string): string {
  const name = [...file].filter((c) => /[\p{L}\p{N}_-]/u.test(c)).join("");
  if (!name) throw new Error("invalid_role_name: ");
  return name;
}

function saveRole(file: string, content: string): string {
  const name = safeName(file);
  const stored = load<Record<string, Role>>(KEY.roles, {});
  const existing = listRoles().find((r) => r.file === name);
  stored[name] = {
    file: name,
    id: existing?.id ?? name,
    name: existing?.name ?? name,
    content,
  };
  store(KEY.roles, stored);
  return name;
}

function importRole(path: string): string {
  const stem = path.replace(/\.[^.]+$/, "") || "rol";
  const content =
    pickedContent.get(path) ??
    `---\nid: ${stem}\nnombre: ${stem}\n---\nDescribe aquí las instrucciones del rol.\n`;
  const name = safeName(stem);
  const stored = load<Record<string, Role>>(KEY.roles, {});
  stored[name] = roleFrom(name, content);
  store(KEY.roles, stored);
  return name;
}

function exportMinutes(path: string, content: string): null {
  if (/\.md$/i.test(path)) {
    const blob = new Blob([content], { type: "text/markdown;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = path.split(/[\\/]/).pop() || "minuta.md";
    a.click();
    URL.revokeObjectURL(url);
    return null;
  }
  // El PDF y el DOCX los genera Rust; en la demo no existen.
  throw new Error(`demo_only_export: ${path.split(".").pop() ?? ""}`);
}

// ---------------------------------------------------------------------------
// Selector de archivos y arrastrar y soltar (navegador)
// ---------------------------------------------------------------------------

export function pickFile(options?: { filters?: { extensions: string[] }[] }): Promise<string | null> {
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    const extensions = options?.filters?.[0]?.extensions;
    if (extensions) input.accept = extensions.map((e) => `.${e}`).join(",");
    input.onchange = () => {
      const file = input.files?.[0];
      if (!file) {
        resolve(null);
        return;
      }
      if (/\.md$/i.test(file.name)) {
        file.text().then((text) => {
          pickedContent.set(file.name, text);
          resolve(file.name);
        });
      } else {
        // Solo aporta el nombre: la transcripción es de ejemplo igualmente.
        pickedContent.set(file.name, "");
        resolve(file.name);
      }
    };
    input.click();
  });
}

export function saveDialog(defaultPath?: string): Promise<string | null> {
  return Promise.resolve(defaultPath ?? "minuta.md");
}

export function onDragDrop(cb: (paths: string[]) => void): Promise<() => void> {
  const over = (e: DragEvent) => e.preventDefault();
  const drop = (e: DragEvent) => {
    e.preventDefault();
    const names = Array.from(e.dataTransfer?.files ?? []).map((f) => f.name);
    if (names.length > 0) cb(names);
  };
  window.addEventListener("dragover", over);
  window.addEventListener("drop", drop);
  return Promise.resolve(() => {
    window.removeEventListener("dragover", over);
    window.removeEventListener("drop", drop);
  });
}

// ---------------------------------------------------------------------------
// Despacho de comandos (la misma lista que expone lib.rs)
// ---------------------------------------------------------------------------

export async function handle(cmd: string, args: Record<string, any>): Promise<unknown> {
  switch (cmd) {
    case "list_recordings":
      return history();
    case "search_recordings":
      return search(String(args.query ?? ""));
    case "delete_recording": {
      const id = Number(args.id);
      store(
        KEY.history,
        history().filter((r) => r.id !== id),
      );
      return null;
    }
    case "start_recording":
      return startRecording();
    case "stop_recording":
      return stopRecording();
    case "list_input_devices":
      // Micrófonos de mentira para probar el desplegable en la demo web.
      return ["Micrófono integrado (demo)", "Auriculares USB (demo)"];
    case "list_models":
      return listModels();
    case "download_model":
      return downloadModel(String(args.id));
    case "prepare_audio":
      return String(args.input ?? "");
    case "transcribe":
    case "transcribe_api":
      return runTranscription(String(args.language ?? "es"));
    case "cancel_transcription":
      cancelRequested = true;
      return null;
    case "get_settings":
      return load<Settings>(KEY.settings, DEFAULT_SETTINGS);
    case "save_settings":
      store(KEY.settings, args.settings);
      return null;
    case "has_token":
      return load<Record<string, boolean>>(KEY.tokens, { groq: true })[String(args.provider)] === true;
    case "save_token": {
      // Solo se guarda que existe: el valor del token no se escribe en la web.
      const tokens = load<Record<string, boolean>>(KEY.tokens, { groq: true });
      tokens[String(args.provider)] = true;
      store(KEY.tokens, tokens);
      return null;
    }
    case "delete_token": {
      const tokens = load<Record<string, boolean>>(KEY.tokens, { groq: true });
      tokens[String(args.provider)] = false;
      store(KEY.tokens, tokens);
      return null;
    }
    case "get_lang":
      return localStorage.getItem(KEY.lang);
    case "set_lang":
      localStorage.setItem(KEY.lang, String(args.lang));
      return null;
    case "list_roles":
      return listRoles();
    case "save_role":
      return saveRole(String(args.file), String(args.content));
    case "import_role":
      return importRole(String(args.path));
    case "generate_minutes": {
      const total = 3;
      emit("minutes-progress", { done: 0, total });
      await sleep(700);
      emit("minutes-progress", { done: 1, total });
      await sleep(700);
      emit("minutes-progress", { done: 2, total });
      await sleep(400);
      return buildMinutes(String(args.transcript ?? ""), String(args.lang ?? "es"));
    }
    case "export_minutes":
      return exportMinutes(String(args.path ?? ""), String(args.content ?? ""));
    default:
      throw new Error(`demo_only_command: ${cmd}`);
  }
}
