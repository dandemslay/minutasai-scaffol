use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::{
    fs::File,
    io::BufWriter,
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc, Arc, Mutex,
    },
    thread::JoinHandle,
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter};

type Wav = Arc<Mutex<Option<hound::WavWriter<BufWriter<File>>>>>;

pub struct Recorder {
    stop_tx: mpsc::Sender<()>,
    handle: JoinHandle<Result<(), String>>,
    path: PathBuf,
}

impl Recorder {
    pub fn stop(self) -> Result<String, String> {
        let _ = self.stop_tx.send(());
        self.handle
            .join()
            .map_err(|_| "El hilo de audio falló".to_string())??;
        Ok(self.path.to_string_lossy().into_owned())
    }
}

pub fn start(path: PathBuf, app: AppHandle) -> Result<Recorder, String> {
    let (stop_tx, stop_rx) = mpsc::channel::<()>();
    let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
    let p = path.clone();
    // cpal::Stream no es Send: vive y muere dentro de este hilo.
    let handle = std::thread::spawn(move || run(p, stop_rx, ready_tx, app));
    ready_rx.recv().map_err(|e| e.to_string())??;
    Ok(Recorder { stop_tx, handle, path })
}

fn run(
    path: PathBuf,
    stop_rx: mpsc::Receiver<()>,
    ready_tx: mpsc::Sender<Result<(), String>>,
    app: AppHandle,
) -> Result<(), String> {
    let (stream, writer) = match build(&path, &app) {
        Ok(v) => {
            let _ = ready_tx.send(Ok(()));
            v
        }
        Err(e) => {
            let _ = ready_tx.send(Err(e.clone()));
            return Err(e);
        }
    };
    let _ = stop_rx.recv();
    drop(stream);
    if let Some(w) = writer.lock().map_err(|e| e.to_string())?.take() {
        w.finalize().map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn push<T: Copy>(w: &Wav, data: &[T], conv: impl Fn(T) -> i16) {
    if let Ok(mut guard) = w.lock() {
        if let Some(writer) = guard.as_mut() {
            for s in data {
                let _ = writer.write_sample(conv(*s));
            }
        }
    }
}

/// Pico absoluto del buffer en [0, 1], normalizado al formato de muestra.
fn peak_f32(data: &[f32]) -> f32 {
    data.iter().fold(0.0, |m, s| m.max(s.abs()))
}

fn peak_i16(data: &[i16]) -> f32 {
    data.iter().fold(0.0f32, |m, s| m.max(s.abs() as f32)) / i16::MAX as f32
}

/// Emite `audio-level` (0..1) a la UI, como máximo cada 100 ms: el callback
/// de cpal es en tiempo real y no debe saturar el canal de eventos.
struct LevelReporter {
    app: AppHandle,
    last_ms: AtomicU64,
}

impl LevelReporter {
    fn new(app: AppHandle) -> Self {
        Self {
            app,
            last_ms: AtomicU64::new(0),
        }
    }

    fn report(&self, peak: f32) {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let prev = self.last_ms.load(Ordering::Relaxed);
        // Solo avanza el marcador si de verdad vamos a emitir (evita carriles).
        if now.saturating_sub(prev) < 100 {
            return;
        }
        if self
            .last_ms
            .compare_exchange(prev, now, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
        {
            let _ = self.app.emit("audio-level", (peak.clamp(0.0, 1.0) * 100.0).round() / 100.0);
        }
    }
}

fn build(path: &PathBuf, app: &AppHandle) -> Result<(cpal::Stream, Wav), String> {
    let host = cpal::default_host();
    // En Windows (WASAPI), abrir un dispositivo de SALIDA como entrada
    // activa el modo loopback: captura lo que suena por los parlantes.
    let device = host
        .default_output_device()
        .ok_or("No hay dispositivo de salida de audio")?;
    let supported = device.default_output_config().map_err(|e| e.to_string())?;

    let spec = hound::WavSpec {
        channels: supported.channels(),
        sample_rate: supported.sample_rate().0,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let writer: Wav = Arc::new(Mutex::new(Some(
        hound::WavWriter::create(path, spec).map_err(|e| e.to_string())?,
    )));
    let w = writer.clone();
    let err_fn = |e| eprintln!("Error en el stream de audio: {e}");
    let level = Arc::new(LevelReporter::new(app.clone()));

    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => device.build_input_stream(
            &supported.clone().into(),
            move |data: &[f32], _| {
                level.report(peak_f32(data));
                push(&w, data, |s| (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16)
            },
            err_fn,
            None,
        ),
        cpal::SampleFormat::I16 => device.build_input_stream(
            &supported.clone().into(),
            move |data: &[i16], _| {
                level.report(peak_i16(data));
                push(&w, data, |s| s)
            },
            err_fn,
            None,
        ),
        other => return Err(format!("Formato de muestra no soportado: {other:?}")),
    }
    .map_err(|e| e.to_string())?;

    stream.play().map_err(|e| e.to_string())?;
    Ok((stream, writer))
}
