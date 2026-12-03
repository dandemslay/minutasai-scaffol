use serde::Serialize;
use std::{
    fs,
    io::{Cursor, Read, Write},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::Duration,
};
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_shell::ShellExt;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

use crate::errors::{
    self, EMPTY_AUDIO, FFMPEG_FAILED, INVALID_AUDIO_FORMAT, MODEL_NOT_DOWNLOADED,
    TRANSCRIPTION_CANCELLED,
};

const BASE_URL: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main";

// (id, archivo, descripción)
const MODELS: [(&str, &str, &str); 4] = [
    ("tiny", "ggml-tiny.bin", "Tiny: el más rápido, menos preciso"),
    ("base", "ggml-base.bin", "Base: rápido"),
    ("small", "ggml-small.bin", "Small: equilibrio recomendado"),
    (
        "large-v3-turbo",
        "ggml-large-v3-turbo-q5_0.bin",
        "Large v3 turbo (q5): mejor calidad, más lento",
    ),
];

#[derive(Serialize)]
pub struct ModelInfo {
    id: String,
    label: String,
    installed: bool,
}

#[derive(Serialize, Clone)]
struct Progress {
    id: String,
    downloaded: u64,
    total: u64,
}

#[derive(Serialize)]
pub struct Segment {
    start_ms: i64,
    end_ms: i64,
    text: String,
}

#[derive(Serialize)]
pub struct Transcript {
    text: String,
    segments: Vec<Segment>,
    txt_path: String,
    srt_path: String,
}

/// Estado compartido entre la UI y las transcripciones en curso.
#[derive(Default)]
pub struct TranscribeState {
    cancel: Arc<AtomicBool>,
}

/// Cancela la transcripción en curso (local o por API).
#[tauri::command]
pub fn cancel_transcription(cancel_state: State<TranscribeState>) {
    cancel_state.cancel.store(true, Ordering::Relaxed);
}

fn model_file(id: &str) -> Result<&'static str, String> {
    MODELS
        .iter()
        .find(|m| m.0 == id)
        .map(|m| m.1)
        .ok_or_else(|| format!("Modelo desconocido: {id}"))
}

fn models_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(crate::data_dir(app)?.join("models"))
}

#[tauri::command]
pub fn list_models(app: AppHandle) -> Result<Vec<ModelInfo>, String> {
    let dir = models_dir(&app)?;
    Ok(MODELS
        .iter()
        .map(|(id, file, label)| ModelInfo {
            id: id.to_string(),
            label: label.to_string(),
            installed: dir.join(file).exists(),
        })
        .collect())
}

#[tauri::command]
pub async fn download_model(app: AppHandle, id: String) -> Result<String, String> {
    let file = model_file(&id)?;
    let dir = models_dir(&app)?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let dest = dir.join(file);
    if dest.exists() {
        return Ok(dest.to_string_lossy().into_owned());
    }
    let url = format!("{BASE_URL}/{file}");

    tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        let resp = ureq::get(&url).call().map_err(|e| e.to_string())?;
        let total: u64 = resp
            .header("Content-Length")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let mut reader = resp.into_reader();
        let part = dest.with_extension("part");
        let mut out = fs::File::create(&part).map_err(|e| e.to_string())?;
        let mut buf = vec![0u8; 64 * 1024];
        let (mut done, mut last) = (0u64, 0u64);
        loop {
            let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
            done += n as u64;
            if done - last > 512 * 1024 {
                last = done;
                let _ = app.emit("model-progress", Progress { id: id.clone(), downloaded: done, total });
            }
        }
        out.flush().map_err(|e| e.to_string())?;
        drop(out);
        fs::rename(&part, &dest).map_err(|e| e.to_string())?;
        let _ = app.emit("model-progress", Progress { id: id.clone(), downloaded: done, total: done });
        Ok(dest.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Convierte cualquier audio o video a WAV 16 kHz mono con el sidecar de ffmpeg.
#[tauri::command]
pub async fn prepare_audio(app: AppHandle, input: String) -> Result<String, String> {
    let dir = crate::data_dir(&app)?.join("work");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stem = PathBuf::from(&input)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("audio")
        .to_string();
    let output = dir.join(format!("{stem}-16k.wav"));

    let args: Vec<String> = vec![
        "-y".into(),
        "-i".into(),
        input,
        "-vn".into(),
        "-ar".into(),
        "16000".into(),
        "-ac".into(),
        "1".into(),
        "-c:a".into(),
        "pcm_s16le".into(),
        output.to_string_lossy().into_owned(),
    ];
    let result = app
        .shell()
        .sidecar("ffmpeg")
        .map_err(|e| e.to_string())?
        .args(args)
        .output()
        .await
        .map_err(|e| e.to_string())?;

    if !result.status.success() {
        let err = String::from_utf8_lossy(&result.stderr);
        let last = err.lines().last().unwrap_or("error desconocido");
        return Err(errors::err(FFMPEG_FAILED, last));
    }
    Ok(output.to_string_lossy().into_owned())
}

fn read_samples(path: &str) -> Result<Vec<f32>, String> {
    let mut reader = hound::WavReader::open(path).map_err(|e| e.to_string())?;
    let spec = reader.spec();
    if spec.sample_rate != 16_000 || spec.channels != 1 || spec.bits_per_sample != 16 {
        return Err(errors::err(
            INVALID_AUDIO_FORMAT,
            "El audio debe ser WAV 16 kHz mono. Usa prepare_audio primero.",
        ));
    }
    reader
        .samples::<i16>()
        .map(|s| s.map(|v| v as f32 / 32768.0).map_err(|e| e.to_string()))
        .collect()
}

pub fn srt_time(ms: i64) -> String {
    let (h, m, s, r) = (ms / 3_600_000, (ms / 60_000) % 60, (ms / 1000) % 60, ms % 1000);
    format!("{h:02}:{m:02}:{s:02},{r:03}")
}

#[tauri::command]
pub async fn transcribe(
    app: AppHandle,
    cancel_state: State<'_, TranscribeState>,
    audio_path: String,
    model: String,
    language: String,
) -> Result<Transcript, String> {
    let model_path = models_dir(&app)?.join(model_file(&model)?);
    if !model_path.exists() {
        return Err(errors::err(MODEL_NOT_DOWNLOADED, "El modelo no está descargado"));
    }
    let out_dir = crate::data_dir(&app)?.join("transcripts");
    fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
    let stem = PathBuf::from(&audio_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("transcripcion")
        .to_string();

    let cancel = cancel_state.cancel.clone();
    cancel.store(false, Ordering::Relaxed);
    let app2 = app.clone();

    tauri::async_runtime::spawn_blocking(move || -> Result<Transcript, String> {
        let samples = read_samples(&audio_path)?;

        let ctx = WhisperContext::new_with_params(
            model_path.to_str().ok_or("Ruta de modelo inválida")?,
            WhisperContextParameters::default(),
        )
        .map_err(|e| e.to_string())?;
        let mut state = ctx.create_state().map_err(|e| e.to_string())?;

        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_language(if language == "auto" { None } else { Some(language.as_str()) });
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_special(false);
        params.set_print_timestamps(false);
        params.set_n_threads(
            std::thread::available_parallelism().map(|n| n.get() as i32).unwrap_or(4),
        );

        // Progreso real: whisper reporta porcentaje (0-100) durante la decodificación.
        let mut last_pct = -1i32;
        params.set_progress_callback_safe(move |pct: i32| {
            let p = pct.clamp(0, 100);
            if p != last_pct {
                last_pct = p;
                let _ = app2.emit("transcribe-progress", Step { done: p as usize, total: 100 });
            }
        });
        // Cancelación: el callback de aborto de whisper.cpp se consulta durante whisper_full.
        let flag = cancel.clone();
        params.set_abort_callback_safe(move || flag.load(Ordering::Relaxed));

        state.full(params, &samples).map_err(|e| e.to_string())?;
        if cancel.load(Ordering::Relaxed) {
            return Err(errors::err(TRANSCRIPTION_CANCELLED, "Transcripción cancelada"));
        }

        let n = state.full_n_segments().map_err(|e| e.to_string())?;
        let mut segments = Vec::new();
        for i in 0..n {
            let text = state.full_get_segment_text(i).map_err(|e| e.to_string())?;
            let t0 = state.full_get_segment_t0(i).map_err(|e| e.to_string())?;
            let t1 = state.full_get_segment_t1(i).map_err(|e| e.to_string())?;
            // Whisper entrega centisegundos
            segments.push(Segment { start_ms: t0 * 10, end_ms: t1 * 10, text: text.trim().to_string() });
        }

        save_transcript(&out_dir, &stem, segments)
    })
    .await
    .map_err(|e| e.to_string())?
}

fn save_transcript(out_dir: &PathBuf, stem: &str, segments: Vec<Segment>) -> Result<Transcript, String> {
    let text = segments.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join("\n");
    let srt: String = segments
        .iter()
        .enumerate()
        .map(|(i, s)| format!("{}\n{} --> {}\n{}\n\n", i + 1, srt_time(s.start_ms), srt_time(s.end_ms), s.text))
        .collect();
    let txt_path = out_dir.join(format!("{stem}.txt"));
    let srt_path = out_dir.join(format!("{stem}.srt"));
    fs::write(&txt_path, &text).map_err(|e| e.to_string())?;
    fs::write(&srt_path, &srt).map_err(|e| e.to_string())?;
    Ok(Transcript {
        text,
        segments,
        txt_path: txt_path.to_string_lossy().into_owned(),
        srt_path: srt_path.to_string_lossy().into_owned(),
    })
}

// ---------- Transcripción por API (Groq, OpenAI, Hugging Face) ----------

const SR: usize = 16_000;
/// Partes de 10 minutos: ~19 MB en WAV 16 kHz mono, por debajo del límite de 25 MB de las APIs tipo OpenAI.
const CHUNK_SECS: usize = 600;

#[derive(Serialize, Clone)]
struct Step {
    done: usize,
    total: usize,
}

fn wav_bytes(samples: &[f32]) -> Result<Vec<u8>, String> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: SR as u32,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut cur = Cursor::new(Vec::new());
    {
        let mut w = hound::WavWriter::new(&mut cur, spec).map_err(|e| e.to_string())?;
        for s in samples {
            w.write_sample((s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16)
                .map_err(|e| e.to_string())?;
        }
        w.finalize().map_err(|e| e.to_string())?;
    }
    Ok(cur.into_inner())
}

fn multipart(fields: &[(&str, &str)], file_name: &str, file: &[u8]) -> (String, Vec<u8>) {
    let boundary = "----minutasai7MA4YWxkTrZu0gW";
    let mut body: Vec<u8> = Vec::new();
    for (k, v) in fields {
        body.extend(
            format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n").as_bytes(),
        );
    }
    body.extend(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{file_name}\"\r\nContent-Type: audio/wav\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend(file);
    body.extend(format!("\r\n--{boundary}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={boundary}"), body)
}

fn post_bytes(url: &str, key: &str, content_type: &str, body: &[u8]) -> Result<serde_json::Value, String> {
    let mut attempt: u64 = 0;
    loop {
        let r = ureq::post(url)
            .timeout(Duration::from_secs(300))
            .set("Authorization", &format!("Bearer {key}"))
            .set("Content-Type", content_type)
            .send_bytes(body);
        match r {
            Ok(resp) => return resp.into_json().map_err(|e| e.to_string()),
            Err(ureq::Error::Status(code, resp)) if (code == 429 || code >= 500) && attempt < 3 => {
                let wait = resp
                    .header("Retry-After")
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(5 * (attempt + 1))
                    .min(60);
                attempt += 1;
                thread::sleep(Duration::from_secs(wait));
            }
            Err(ureq::Error::Status(code, resp)) => {
                let detail = resp.into_string().unwrap_or_default();
                return Err(format!("El proveedor respondió {code}: {detail}"));
            }
            Err(e) => return Err(e.to_string()),
        }
    }
}

/// Transcribe con un Whisper alojado. Reutiliza el token guardado en Ajustes para ese proveedor.
#[tauri::command]
pub async fn transcribe_api(
    app: AppHandle,
    cancel_state: State<'_, TranscribeState>,
    audio_path: String,
    engine: String,
    language: String,
) -> Result<Transcript, String> {
    let (url, model): (&'static str, Option<&'static str>) = match engine.as_str() {
        "groq" => ("https://api.groq.com/openai/v1/audio/transcriptions", Some("whisper-large-v3-turbo")),
        "openai" => ("https://api.openai.com/v1/audio/transcriptions", Some("whisper-1")),
        "huggingface" => ("https://router.huggingface.co/hf-inference/models/openai/whisper-large-v3", None),
        other => return Err(format!("Motor desconocido: {other}")),
    };
    let key = crate::llm::get_key(&engine).ok_or("Falta el token de este proveedor. Guárdalo en Ajustes.")?;
    let out_dir = crate::data_dir(&app)?.join("transcripts");
    fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
    let stem = PathBuf::from(&audio_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("transcripcion")
        .to_string();

    let cancel = cancel_state.cancel.clone();
    cancel.store(false, Ordering::Relaxed);

    tauri::async_runtime::spawn_blocking(move || -> Result<Transcript, String> {
        let samples = read_samples(&audio_path)?;
        let chunk = CHUNK_SECS * SR;
        let total = (samples.len() + chunk - 1) / chunk;
        if total == 0 {
            return Err(errors::err(EMPTY_AUDIO, "El audio está vacío"));
        }
        let mut segments: Vec<Segment> = Vec::new();

        for (i, part) in samples.chunks(chunk).enumerate() {
            // La cancelación surte efecto entre partes de 10 minutos.
            if cancel.load(Ordering::Relaxed) {
                return Err(errors::err(TRANSCRIPTION_CANCELLED, "Transcripción cancelada"));
            }
            let _ = app.emit("transcribe-progress", Step { done: i, total });
            let offset_ms = (i * CHUNK_SECS * 1000) as i64;
            let part_ms = (part.len() * 1000 / SR) as i64;
            let wav = wav_bytes(part)?;

            match model {
                Some(m) => {
                    let mut fields = vec![("model", m), ("response_format", "verbose_json")];
                    if language != "auto" {
                        fields.push(("language", language.as_str()));
                    }
                    let (ct, body) = multipart(&fields, "audio.wav", &wav);
                    let v = post_bytes(url, &key, &ct, &body)?;
                    if let Some(arr) = v["segments"].as_array() {
                        for s in arr {
                            let t = s["text"].as_str().unwrap_or("").trim();
                            if t.is_empty() {
                                continue;
                            }
                            segments.push(Segment {
                                start_ms: offset_ms + (s["start"].as_f64().unwrap_or(0.0) * 1000.0) as i64,
                                end_ms: offset_ms + (s["end"].as_f64().unwrap_or(0.0) * 1000.0) as i64,
                                text: t.to_string(),
                            });
                        }
                    } else if let Some(t) = v["text"].as_str() {
                        if !t.trim().is_empty() {
                            segments.push(Segment { start_ms: offset_ms, end_ms: offset_ms + part_ms, text: t.trim().to_string() });
                        }
                    }
                }
                None => {
                    let v = post_bytes(url, &key, "audio/wav", &wav)?;
                    if let Some(t) = v["text"].as_str() {
                        if !t.trim().is_empty() {
                            segments.push(Segment { start_ms: offset_ms, end_ms: offset_ms + part_ms, text: t.trim().to_string() });
                        }
                    }
                }
            }
        }
        let _ = app.emit("transcribe-progress", Step { done: total, total });
        save_transcript(&out_dir, &stem, segments)
    })
    .await
    .map_err(|e| e.to_string())?
}
