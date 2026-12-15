/**
 * Grabación real en el navegador (versión web/PWA).
 *
 * Fuentes:
 *
 * - **Audio del sistema**: `getDisplayMedia` con la casilla de "compartir
 *   audio del sistema" (en Windows/Chrome captura todo lo que suena en la
 *   máquina — incluido el audio remoto de una VDI—; en macOS/iOS solo el de
 *   la pestaña elegida).
 * - **Micrófono**: `getUserMedia`, de un dispositivo concreto, por defecto
 *   o todos a la vez (mezcla), igual que la app de escritorio.
 *
 * Todo se mezcla a mono y se muestrea a 16 kHz con un `AudioWorklet` (el
 * mismo módulo se inyecta desde un Blob, así no hace falta empaquetarlo) y
 * el resultado se guarda como WAV.
 */
import { SAMPLE_RATE, concatFloat32, encodeWav } from "./wav";

/** Debe coincidir con MIC_ALL de App.tsx y audio.rs. */
const MIC_ALL = "@all";

/** Códigos de error: mismo formato `codigo: detalle` que en Rust. */
function err(code: string, detail = ""): Error {
  return new Error(detail ? `${code}: ${detail}` : `${code}: `);
}

export type RecorderHooks = {
  /** Nivel de la mezcla (0..1), ya limitado a ~10/s. */
  level: (value: number) => void;
  /** Fallo traducible (se muestra como `recording-error` en la interfaz). */
  error: (code: string, detail?: string) => void;
};

export type StartOptions = { withMic: boolean; micDevice: string | null };

function lang(): "es" | "en" {
  try {
    return localStorage.getItem("minutasai.lang") === "en" ? "en" : "es";
  } catch {
    return "es";
  }
}

function displayName(device: MediaDeviceInfo, index: number): string {
  // Sin permiso aún el navegador no da nombre: usamos uno estable por
  // posición para que el desplegable y la selección coincidan.
  return (
    device.label || (lang() === "en" ? `Microphone ${index + 1}` : `Micrófono ${index + 1}`)
  );
}

/** Nombre de la salida de audio cuando el navegador no lo da. */
function outputAlias(index: number): string {
  return lang() === "en" ? `Output ${index + 1}` : `Salida ${index + 1}`;
}

async function inputDevices(): Promise<MediaDeviceInfo[]> {
  const all = await navigator.mediaDevices.enumerateDevices();
  return all.filter((d) => d.kind === "audioinput");
}

/**
 * Diagnóstico para `no_input_device`: mismos `in=/out=` que la app de
 * escritorio, para distinguir "la VM no tiene micrófono" de "no hay nada".
 */
async function endpointsDiag(): Promise<string> {
  try {
    const all = await navigator.mediaDevices.enumerateDevices();
    const inputs = all.filter((d) => d.kind === "audioinput").map((d, i) => displayName(d, i));
    // Sin permiso el navegador no da nombre ni identificador: usamos uno
    // estable por posición para no mostrar `[]` vacío.
    const outputs = all
      .filter((d) => d.kind === "audiooutput")
      .map((d, i) => d.label || d.deviceId || outputAlias(i));
    const part = (label: string, names: string[]) =>
      names.length > 0 ? `${label}=${names.length} [${names.join(", ")}]` : `${label}=0`;
    return `${part("in", inputs)}; ${part("out", outputs)}`;
  } catch {
    return "in=?; out=?";
  }
}

/** Nombres de los micrófonos para el desplegable de la interfaz. */
export async function listInputDevices(): Promise<string[]> {
  const devices = await inputDevices();
  return devices.map((d, i) => displayName(d, i));
}

/** Módulo del AudioWorklet, inyectado desde un Blob (sin fichero aparte). */
const WORKLET_SOURCE = `
class MinutasaiCapture extends AudioWorkletProcessor {
  process(inputs) {
    const input = inputs[0];
    if (input && input.length > 0 && input[0] && input[0].length > 0) {
      const copy = new Float32Array(input[0].length);
      copy.set(input[0]);
      this.port.postMessage(copy, [copy.buffer]);
    }
    return true;
  }
}
registerProcessor("minutasai-capture", MinutasaiCapture);
`;

/** Instancia grabando ahora mismo (la usa main.tsx para no recargar a mitad). */
let active: WebRecorder | null = null;

/** `true` mientras dure una grabación. */
export function isRecordingActive(): boolean {
  return active !== null;
}

export class WebRecorder {
  private hooks: RecorderHooks;
  private ctx: AudioContext | null = null;
  private streams: MediaStream[] = [];
  private nodes: AudioNode[] = [];
  private chunks: Float32Array[] = [];
  private startedAt = 0;
  private stopping = false;
  private lastLevelAt = 0;
  private onVisibility = (() => {}) as EventListener;
  private trackListeners: { track: MediaStreamTrack; fn: () => void }[] = [];

  constructor(hooks: RecorderHooks) {
    this.hooks = hooks;
  }

  get active(): boolean {
    return this.ctx !== null;
  }

  /** Ruta (nombre de fichero) de la grabación en curso. */
  get path(): string {
    const d = new Date();
    const p = (n: number) => String(n).padStart(2, "0");
    return `grabacion-${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}-${p(
      d.getHours(),
    )}-${p(d.getMinutes())}-${p(d.getSeconds())}.wav`;
  }

  async start(options: StartOptions): Promise<void> {
    if (this.ctx) throw err("already_recording");

    // 1) Micrófono ANTES de pedir la pantalla: así el error es claro y no
    //    se queda el diálogo de compartir en el aire.
    let micStreams: MediaStream[] = [];
    if (options.withMic) {
      micStreams = await this.openMicrophones(options.micDevice);
    }

    // 2) Audio del sistema: el navegador exige pedir vídeo (aunque solo
    //    queramos audio) y el usuario debe marcar "compartir audio".
    let display: MediaStream;
    try {
      display = await navigator.mediaDevices.getDisplayMedia({ video: true, audio: true });
    } catch (e) {
      micStreams.forEach((s) => s.getTracks().forEach((t) => t.stop()));
      throw err("share_system_audio", e instanceof Error ? e.name : String(e));
    }
    const systemTracks = display.getAudioTracks();
    // El vídeo no hace falta: lo paramos en cuanto llega.
    display.getVideoTracks().forEach((t) => t.stop());
    if (systemTracks.length === 0) {
      micStreams.forEach((s) => s.getTracks().forEach((t) => t.stop()));
      throw err("share_system_audio", "sin pista de audio del sistema");
    }

    try {
      await this.buildGraph(systemTracks, micStreams);
    } catch (e) {
      [...micStreams, display].forEach((s) => s.getTracks().forEach((t) => t.stop()));
      // Si el contexto llegó a crearse, lo cerramos: si no, el siguiente
      // intento fallaría con `already_recording`.
      this.abortContext();
      throw err("audio_thread_failed", e instanceof Error ? e.message : String(e));
    }

    this.startedAt = Date.now();
    this.stopping = false;
    active = this;
  }

  /** Cierra un contexto que quedó a medias (fallo al montar la cadena). */
  private abortContext(): void {
    const ctx = this.ctx;
    this.ctx = null;
    ctx?.close().catch(() => {});
  }

  /** Abre uno o varios micrófonos; lanza el error traducible que corresponda. */
  private async openMicrophones(selection: string | null): Promise<MediaStream[]> {
    const devices = await inputDevices().catch(() => [] as MediaDeviceInfo[]);
    const base = { echoCancellation: true, noiseSuppression: true, autoGainControl: true };

    const ask = (constraints: MediaTrackConstraints): Promise<MediaStream> =>
      navigator.mediaDevices.getUserMedia({ audio: constraints });

    if (selection === MIC_ALL) {
      if (devices.length === 0) throw err("no_input_device", await endpointsDiag());
      const streams: MediaStream[] = [];
      for (const [i, device] of devices.entries()) {
        try {
          streams.push(await ask({ ...base, deviceId: { exact: device.deviceId } }));
        } catch (e) {
          // Con "todos" un micrófono que falle no aborta la grabación.
          console.warn(`No se pudo abrir el micrófono ${i}:`, e);
        }
      }
      if (streams.length === 0) throw err("mic_open_failed", await endpointsDiag());
      return streams;
    }

    if (selection) {
      // El nombre puede ser la etiqueta real o el alias "Micrófono N" que
      // mostramos sin permiso: en ese caso la posición es la identidad.
      const devicesNow = await inputDevices();
      let index = devicesNow.findIndex((d, i) => displayName(d, i) === selection);
      if (index < 0) {
        const alias = /(\d+)$/.exec(selection);
        if (alias) index = Number(alias[1]) - 1;
      }
      const device = index >= 0 ? devicesNow[index] : undefined;
      if (!device) throw err("mic_device_not_found", selection);
      try {
        return [await ask({ ...base, deviceId: { exact: device.deviceId } })];
      } catch (e) {
        throw micError(e, await endpointsDiag());
      }
    }

    // Micrófono por defecto del sistema.
    try {
      return [await ask(base)];
    } catch (e) {
      throw micError(e, await endpointsDiag());
    }
  }

  /** Monta la mezcla sistema+micrófono → capturador → silencio. */
  private async buildGraph(systemTracks: MediaStreamTrack[], micStreams: MediaStream[]): Promise<void> {
    const ctx = new AudioContext({ sampleRate: SAMPLE_RATE });
    this.ctx = ctx;
    await ctx.resume().catch(() => {});

    const mix = ctx.createGain();
    mix.channelCount = 1; // fuerza la mezcla a mono (lo que pide Whisper)
    mix.channelCountMode = "explicit";

    const sources: MediaStreamAudioSourceNode[] = [ctx.createMediaStreamSource(new MediaStream(systemTracks))];
    for (const stream of micStreams) sources.push(ctx.createMediaStreamSource(stream));

    const workletUrl = URL.createObjectURL(new Blob([WORKLET_SOURCE], { type: "text/javascript" }));
    try {
      await ctx.audioWorklet.addModule(workletUrl);
    } finally {
      URL.revokeObjectURL(workletUrl);
    }
    const capture = new AudioWorkletNode(ctx, "minutasai-capture", {
      numberOfInputs: 1,
      numberOfOutputs: 1,
      outputChannelCount: [1],
    });

    // El navegador solo procesa la cadena si llega al destino: la cerramos
    // con ganancia 0 para oír exactamente nada.
    const mute = ctx.createGain();
    mute.gain.value = 0;

    for (const source of sources) {
      source.connect(mix);
      this.nodes.push(source);
    }
    mix.connect(capture);
    capture.connect(mute);
    mute.connect(ctx.destination);
    this.nodes.push(mix, capture, mute);

    capture.port.onmessage = (ev: MessageEvent<Float32Array>) => {
      this.onBlock(ev.data);
    };

    this.streams = [new MediaStream(systemTracks), ...micStreams];
    this.watchTracks(systemTracks, micStreams);

    // Un AudioContext en una pestaña en segundo plano puede suspenderse:
    // al volver a primer plano lo reanudamos.
    this.onVisibility = () => {
      if (document.visibilityState === "visible") ctx.resume().catch(() => {});
    };
    document.addEventListener("visibilitychange", this.onVisibility);
  }

  /** Si el navegador deja de compartir o se desconecta el micro, avisa. */
  private watchTracks(systemTracks: MediaStreamTrack[], micStreams: MediaStream[]): void {
    const watch = (track: MediaStreamTrack, code: string) => {
      const fn = () => {
        if (!this.stopping) this.hooks.error(code);
      };
      track.addEventListener("ended", fn);
      this.trackListeners.push({ track, fn });
    };
    systemTracks.forEach((t) => watch(t, "system_audio_lost"));
    micStreams.forEach((s) => s.getTracks().forEach((t) => watch(t, "mic_lost")));
  }

  private onBlock(data: Float32Array): void {
    this.chunks.push(data);
    const now = performance.now();
    if (now - this.lastLevelAt < 100) return; // ~10 eventos/s como en escritorio
    this.lastLevelAt = now;
    let peak = 0;
    for (let i = 0; i < data.length; i += 1) {
      const v = data[i] < 0 ? -data[i] : data[i];
      if (v > peak) peak = v;
    }
    this.hooks.level(peak);
  }

  /** Detiene la grabación y devuelve el WAV listo para guardar. */
  async stop(): Promise<{ blob: Blob; durationMs: number }> {
    const ctx = this.ctx;
    if (!ctx) throw err("no_recording");
    this.stopping = true;

    document.removeEventListener("visibilitychange", this.onVisibility);
    for (const { track, fn } of this.trackListeners) track.removeEventListener("ended", fn);
    this.trackListeners = [];
    for (const stream of this.streams) stream.getTracks().forEach((t) => t.stop());
    for (const node of this.nodes) node.disconnect();
    this.streams = [];
    this.nodes = [];
    this.ctx = null;
    active = null;
    await ctx.close().catch(() => {});

    const durationMs = Date.now() - this.startedAt;
    const blob = encodeWav(concatFloat32(this.chunks));
    this.chunks = [];
    this.startedAt = 0;
    return { blob, durationMs };
  }
}

function micError(e: unknown, diag: string): Error {
  const name = e instanceof Error ? e.name : String(e);
  if (name === "NotFoundError" || name === "OverconstrainedError") {
    return err("no_input_device", diag);
  }
  // NotAllowedError (permiso denegado), NotReadableError (en uso)…
  return err("mic_open_failed", name);
}
