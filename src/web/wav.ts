/**
 * Audio WAV para la versión web.
 *
 * La app de escritorio graba WAV con Rust. En el navegador grabamos con un
 * `AudioContext` fijado a 16 kHz (la frecuencia que usa Whisper), así el WAV
 * que queda guardado ya está listo para transcribir y también se puede
 * reproducir en cualquier navegador.
 */

/** Frecuencia que usa Whisper (y que fija el AudioContext al grabar). */
export const SAMPLE_RATE = 16000;

/** Une los bloques que manda el capturador en un solo Float32Array. */
export function concatFloat32(chunks: Float32Array[]): Float32Array {
  let total = 0;
  for (const c of chunks) total += c.length;
  const out = new Float32Array(total);
  let offset = 0;
  for (const c of chunks) {
    out.set(c, offset);
    offset += c.length;
  }
  return out;
}

/** Muestras (-1..1) → Blob WAV PCM16 mono. */
export function encodeWav(samples: Float32Array, sampleRate = SAMPLE_RATE): Blob {
  const buffer = new ArrayBuffer(44 + samples.length * 2);
  const view = new DataView(buffer);
  const ascii = (offset: number, text: string) => {
    for (let i = 0; i < text.length; i += 1) view.setUint8(offset + i, text.charCodeAt(i));
  };
  ascii(0, "RIFF");
  view.setUint32(4, 36 + samples.length * 2, true);
  ascii(8, "WAVE");
  ascii(12, "fmt ");
  view.setUint32(16, 16, true); // tamaño del subbloque fmt
  view.setUint16(20, 1, true); // PCM
  view.setUint16(22, 1, true); // mono
  view.setUint32(24, sampleRate, true);
  view.setUint32(28, sampleRate * 2, true); // bytes/segundo
  view.setUint16(32, 2, true); // bytes por muestra
  view.setUint16(34, 16, true); // bits por muestra
  ascii(36, "data");
  view.setUint32(40, samples.length * 2, true);
  let offset = 44;
  for (let i = 0; i < samples.length; i += 1, offset += 2) {
    const s = Math.max(-1, Math.min(1, samples[i]));
    view.setInt16(offset, s < 0 ? s * 0x8000 : s * 0x7fff, true);
  }
  return new Blob([buffer], { type: "audio/wav" });
}

/**
 * Lee un WAV PCM16 o PCM float32 (el formato que escribe `encodeWav`).
 * Devuelve `null` si el archivo no es un WAV que sepamos leer: entonces el
 * llamador recurre al decodificador del navegador.
 */
export function parseWav(buf: ArrayBuffer): { samples: Float32Array; sampleRate: number } | null {
  const view = new DataView(buf);
  const ascii = (offset: number, len: number) => {
    let out = "";
    for (let i = 0; i < len; i += 1) out += String.fromCharCode(view.getUint8(offset + i));
    return out;
  };
  if (buf.byteLength < 44 || ascii(0, 4) !== "RIFF" || ascii(8, 4) !== "WAVE") return null;

  let format = 0;
  let channels = 0;
  let sampleRate = 0;
  let bits = 0;
  let data: Uint8Array | null = null;

  let pos = 12;
  while (pos + 8 <= buf.byteLength) {
    const id = ascii(pos, 4);
    const size = view.getUint32(pos + 4, true);
    const body = pos + 8;
    if (id === "fmt ") {
      format = view.getUint16(body, true);
      channels = view.getUint16(body + 2, true);
      sampleRate = view.getUint32(body + 4, true);
      bits = view.getUint16(body + 14, true);
    } else if (id === "data") {
      data = new Uint8Array(buf, body, Math.min(size, buf.byteLength - body));
    }
    pos = body + size + (size % 2);
  }
  if (!data || channels < 1 || sampleRate < 1) return null;
  if (!(format === 1 && bits === 16) && !(format === 3 && bits === 32)) return null;

  const frameSize = channels * (bits / 8);
  const frames = Math.floor(data.length / frameSize);
  const out = new Float32Array(frames);
  const dv = new DataView(data.buffer, data.byteOffset, data.byteLength);
  for (let f = 0; f < frames; f += 1) {
    let acc = 0;
    for (let c = 0; c < channels; c += 1) {
      const at = f * frameSize + c * (bits / 8);
      acc += bits === 16 ? dv.getInt16(at, true) / 32768 : dv.getFloat32(at, true);
    }
    out[f] = acc / channels;
  }
  return { samples: out, sampleRate };
}

/** Re muestreo lineal: suficiente para voz y mucho más barato que un filtro. */
export function resample(input: Float32Array, from: number, to: number): Float32Array {
  if (from === to || input.length === 0) return input;
  const ratio = from / to;
  const out = new Float32Array(Math.max(1, Math.round(input.length / ratio)));
  for (let i = 0; i < out.length; i += 1) {
    const pos = i * ratio;
    const i0 = Math.floor(pos);
    const frac = pos - i0;
    const a = input[i0] ?? 0;
    const b = input[i0 + 1] ?? a;
    out[i] = a + (b - a) * frac;
  }
  return out;
}

/**
 * Cualquier blob de audio (nuestro WAV, mp3, m4a, webm…) → Float32 mono a
 * 16 kHz, listo para Whisper. Los WAVPCM16 se leen a mano (barato); el
 * resto pasa por el decodificador del navegador.
 */
export async function decodeAudio(blob: Blob): Promise<Float32Array> {
  const bytes = await blob.arrayBuffer();
  if (blob.type.includes("wav") || blob.type === "") {
    try {
      const parsed = parseWav(bytes);
      if (parsed) return resample(parsed.samples, parsed.sampleRate, SAMPLE_RATE);
    } catch {
      /* no era un WAV legible: seguimos con el decodificador del navegador */
    }
  }
  const ctx = new AudioContext();
  try {
    const decoded = await ctx.decodeAudioData(bytes);
    return resample(toMono(decoded), decoded.sampleRate, SAMPLE_RATE);
  } finally {
    ctx.close().catch(() => {});
  }
}

/** Mezcla todos los canales de un AudioBuffer en uno solo. */
function toMono(buffer: AudioBuffer): Float32Array {
  const channels = buffer.numberOfChannels;
  if (channels === 1) return buffer.getChannelData(0).slice();
  const out = new Float32Array(buffer.length);
  for (let c = 0; c < channels; c += 1) {
    const data = buffer.getChannelData(c);
    for (let i = 0; i < data.length; i += 1) out[i] += data[i];
  }
  for (let i = 0; i < out.length; i += 1) out[i] /= channels;
  return out;
}
