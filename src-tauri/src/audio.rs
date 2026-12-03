use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::{
    collections::VecDeque,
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

use crate::errors::{self, AUDIO_THREAD_FAILED, NO_INPUT_DEVICE, NO_OUTPUT_DEVICE, UNSUPPORTED_FORMAT, UNSUPPORTED_MIC_FORMAT};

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
            .map_err(|_| errors::err(AUDIO_THREAD_FAILED, "El hilo de audio falló"))??;
        Ok(self.path.to_string_lossy().into_owned())
    }
}

/// Los dos streams (loopback del sistema y micrófono) viven en el mismo
/// hilo: `cpal::Stream` no es `Send`.
struct Streams {
    _system: cpal::Stream,
    _mic: Option<cpal::Stream>,
}

pub fn start(path: PathBuf, app: AppHandle, with_mic: bool) -> Result<Recorder, String> {
    let (stop_tx, stop_rx) = mpsc::channel::<()>();
    let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
    let p = path.clone();
    // cpal::Stream no es Send: vive y muere dentro de este hilo.
    let handle = std::thread::spawn(move || run(p, stop_rx, ready_tx, app, with_mic));
    ready_rx.recv().map_err(|e| e.to_string())??;
    Ok(Recorder { stop_tx, handle, path })
}

fn run(
    path: PathBuf,
    stop_rx: mpsc::Receiver<()>,
    ready_tx: mpsc::Sender<Result<(), String>>,
    app: AppHandle,
    with_mic: bool,
) -> Result<(), String> {
    let (streams, writer) = match build(&path, &app, with_mic) {
        Ok(v) => {
            let _ = ready_tx.send(Ok(()));
            v
        }
        Err(e) => {
            let _ = ready_tx.send(Err(e.clone()));
            // No dejamos un WAV vacío por medio.
            let _ = std::fs::remove_file(&path);
            return Err(e);
        }
    };
    let _ = stop_rx.recv();
    drop(streams);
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

// ---------- Mezcla de micrófono con el audio del sistema ----------

/// Reinterpola una señal a otra frecuencia de muestreo (lineal).
///
/// El micrófono suele ir a 48 kHz y el audio del sistema a 44,1 kHz (o al
/// revés). Cada bloque de entrada produce las muestras de salida que
/// corresponden a la misma ventana de tiempo.
struct Resampler {
    /// Muestras de entrada por cada muestra de salida.
    ratio: f64,
    /// Posición de la próxima salida, en unidades de muestra de entrada.
    pos: f64,
    /// Muestras de entrada todavía no consumidas.
    pending: VecDeque<f32>,
    /// Índice absoluto de `pending[0]` dentro del flujo de entrada.
    base: u64,
    /// Buffer reutilizable con las muestras de salida del último bloque.
    out: Vec<f32>,
}

impl Resampler {
    fn new(in_rate: u32, out_rate: u32) -> Self {
        Self {
            ratio: in_rate as f64 / out_rate.max(1) as f64,
            pos: 0.0,
            pending: VecDeque::new(),
            base: 0,
            out: Vec::new(),
        }
    }

    /// Agrega una muestra de entrada y deja en `self.out` las muestras de
    /// salida que ya se pueden calcular (hace falta la siguiente para
    /// interpolar).
    fn push_sample(&mut self, sample: f32) {
        self.pending.push_back(sample);
        let end = self.base + self.pending.len() as u64;
        loop {
            let i = self.pos.floor() as u64;
            // Hace falta la muestra siguiente para interpolar.
            if i + 1 >= end {
                break;
            }
            let a = self.pending[(i - self.base) as usize];
            let b = self.pending[(i + 1 - self.base) as usize];
            let f = (self.pos - i as f64) as f32;
            self.out.push(a + (b - a) * f);
            self.pos += self.ratio;
        }
        // Libera lo ya consumido (conservando la muestra actual para interpolar).
        let consumed = (self.pos.floor() as u64).saturating_sub(self.base);
        for _ in 0..consumed {
            self.pending.pop_front();
        }
        self.base += consumed;
    }
}

/// Cola con el audio del micrófono, ya remuestreado a la frecuencia del
/// sistema. El callback de loopback consume una muestra por frame.
struct MicMixer {
    queue: Mutex<VecDeque<f32>>,
    /// Tope de la cola: si los dos relojes se desfasan, se descartan las
    /// muestras más antiguas en vez de acumular memoria sin límite.
    max_len: usize,
}

impl MicMixer {
    fn new(sys_rate: u32) -> Self {
        Self {
            queue: Mutex::new(VecDeque::new()),
            max_len: (sys_rate as usize * 2).max(4096),
        }
    }

    fn push(&self, samples: &[f32]) {
        if let Ok(mut q) = self.queue.lock() {
            q.extend(samples.iter().copied());
            while q.len() > self.max_len {
                q.pop_front();
            }
        }
    }

    fn pull(&self) -> f32 {
        match self.queue.lock() {
            Ok(mut q) => q.pop_front().unwrap_or(0.0),
            Err(_) => 0.0,
        }
    }
}

/// Mezcla el micrófono (mono) sobre las muestras del sistema y acota el
/// resultado a [-1, 1] para evitar saturación. Escribe en `out` para no
/// reservar memoria dentro del callback de audio.
fn mix_frames(
    system: &[f32],
    channels: usize,
    mut mic: impl Iterator<Item = f32>,
    out: &mut Vec<f32>,
) {
    out.clear();
    out.reserve(system.len());
    for frame in system.chunks(channels.max(1)) {
        let m = mic.next().unwrap_or(0.0);
        for &s in frame {
            out.push((s + m).clamp(-1.0, 1.0));
        }
    }
}

fn build(
    path: &PathBuf,
    app: &AppHandle,
    with_mic: bool,
) -> Result<(Streams, Wav), String> {
    let host = cpal::default_host();
    // En Windows (WASAPI), abrir un dispositivo de SALIDA como entrada
    // activa el modo loopback: captura lo que suena por los parlantes.
    let device = host
        .default_output_device()
        .ok_or_else(|| errors::err(NO_OUTPUT_DEVICE, "No hay dispositivo de salida de audio"))?;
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
    let channels = supported.channels().max(1) as usize;
    let sys_rate = supported.sample_rate().0;

    // Micrófono (opcional): se prepara antes del loopback para no perder
    // las primeras muestras.
    let mixer = with_mic.then(|| Arc::new(MicMixer::new(sys_rate)));
    let mut mic_stream: Option<cpal::Stream> = None;

    if let Some(mixer) = &mixer {
        let mic_device = host
            .default_input_device()
            .ok_or_else(|| errors::err(NO_INPUT_DEVICE, "No hay dispositivo de entrada de audio (micrófono)"))?;
        let mic_config = mic_device.default_input_config().map_err(|e| e.to_string())?;
        let mic_channels = mic_config.channels().max(1) as usize;
        let resampler = Arc::new(Mutex::new(Resampler::new(mic_config.sample_rate().0, sys_rate)));
        let mixer = mixer.clone();

        let stream = match mic_config.sample_format() {
            cpal::SampleFormat::F32 => {
                let resampler = resampler.clone();
                let mixer = mixer.clone();
                let mut mono: Vec<f32> = Vec::new();
                let mut scratch: Vec<f32> = Vec::new();
                mic_device.build_input_stream(
                    &mic_config.clone().into(),
                    move |data: &[f32], _| {
                        push_mono(data, mic_channels, &resampler, &mixer, &mut mono, &mut scratch);
                    },
                    err_fn,
                    None,
                )
            }
            cpal::SampleFormat::I16 => {
                let resampler = resampler.clone();
                let mixer = mixer.clone();
                let mut mono: Vec<f32> = Vec::new();
                let mut scratch: Vec<f32> = Vec::new();
                let mut f32_data: Vec<f32> = Vec::new();
                mic_device.build_input_stream(
                    &mic_config.clone().into(),
                    move |data: &[i16], _| {
                        f32_data.clear();
                        f32_data.extend(data.iter().map(|s| *s as f32 / 32768.0));
                        push_mono(
                            &f32_data,
                            mic_channels,
                            &resampler,
                            &mixer,
                            &mut mono,
                            &mut scratch,
                        );
                    },
                    err_fn,
                    None,
                )
            }
            other => {
                return Err(errors::err(
                    UNSUPPORTED_MIC_FORMAT,
                    format!("Formato de muestra del micrófono no soportado: {other:?}"),
                ))
            }
        }
        .map_err(|e| e.to_string())?;

        stream.play().map_err(|e| e.to_string())?;
        mic_stream = Some(stream);
    }

    // Stream de loopback del audio del sistema (también escribe el WAV).
    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => {
            let mixer = mixer.clone();
            let mut buffer: Vec<f32> = Vec::new();
            device.build_input_stream(
                &supported.clone().into(),
                move |data: &[f32], _| {
                    match &mixer {
                        None => {
                            level.report(peak_f32(data));
                            push(&w, data, |s| (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16);
                        }
                        Some(mixer) => {
                            let frames = data.len().div_ceil(channels);
                            let mic = (0..frames).map(|_| mixer.pull());
                            mix_frames(data, channels, mic, &mut buffer);
                            level.report(peak_f32(&buffer));
                            push(&w, &buffer, |s| {
                                (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16
                            });
                        }
                    }
                },
                err_fn,
                None,
            )
        }
        cpal::SampleFormat::I16 => {
            let mixer = mixer.clone();
            let mut buffer: Vec<f32> = Vec::new();
            device.build_input_stream(
                &supported.clone().into(),
                move |data: &[i16], _| {
                    match &mixer {
                        None => {
                            level.report(peak_i16(data));
                            push(&w, data, |s| s);
                        }
                        Some(mixer) => {
                            let frames = data.len().div_ceil(channels);
                            let mic = (0..frames).map(|_| mixer.pull());
                            let f32_data: Vec<f32> =
                                data.iter().map(|s| *s as f32 / 32768.0).collect();
                            mix_frames(&f32_data, channels, mic, &mut buffer);
                            level.report(peak_f32(&buffer));
                            push(&w, &buffer, |s| {
                                (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16
                            });
                        }
                    }
                },
                err_fn,
                None,
            )
        }
        other => return Err(errors::err(UNSUPPORTED_FORMAT, format!("Formato de muestra no soportado: {other:?}"))),
    }
    .map_err(|e| e.to_string())?;

    stream.play().map_err(|e| e.to_string())?;
    Ok((
        Streams {
            _system: stream,
            _mic: mic_stream,
        },
        writer,
    ))
}

/// Convierte el bloque del micrófono a mono, lo remuestrea a la frecuencia
/// del sistema y lo encola para mezclarlo. Reutiliza buffers: el callback
/// de cpal corre en tiempo real.
fn push_mono(
    data: &[f32],
    channels: usize,
    resampler: &Mutex<Resampler>,
    mixer: &MicMixer,
    mono: &mut Vec<f32>,
    scratch: &mut Vec<f32>,
) {
    mono.clear();
    if channels > 1 {
        for frame in data.chunks(channels) {
            mono.push(frame.iter().sum::<f32>() / frame.len() as f32);
        }
    } else {
        mono.extend_from_slice(data);
    }
    if let Ok(mut r) = resampler.lock() {
        scratch.clear();
        r.out.clear();
        for s in mono.iter() {
            r.push_sample(*s);
        }
        scratch.extend_from_slice(&r.out);
        mixer.push(scratch);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Convierte un bloque completo (usado solo en las pruebas).
    fn process(r: &mut Resampler, input: &[f32]) -> Vec<f32> {
        r.out.clear();
        for s in input {
            r.push_sample(*s);
        }
        std::mem::take(&mut r.out)
    }

    #[test]
    fn resampler_misma_frecuencia_conserva_las_muestras() {
        let mut r = Resampler::new(48_000, 48_000);
        let input: Vec<f32> = (0..100).map(|i| i as f32).collect();
        let out = process(&mut r, &input);
        // La última muestra queda en espera para poder interpolar.
        assert_eq!(out.len(), 99);
        assert!((out[0] - 0.0).abs() < 1e-6);
        assert!((out[50] - 50.0).abs() < 1e-6);
    }

    #[test]
    fn resampler_cambia_la_frecuencia() {
        // 44,1 kHz -> 48 kHz: entran 44100 muestras y salen ~48000.
        let mut r = Resampler::new(44_100, 48_000);
        let input: Vec<f32> = (0..44_100).map(|i| i as f32).collect();
        let out = process(&mut r, &input);
        let expected = 44_100.0 * 48_000.0 / 44_100.0;
        assert!(
            (out.len() as f64 - expected).abs() < 3.0,
            "salieron {} muestras, se esperaban ~{expected}",
            out.len()
        );
    }

    #[test]
    fn mix_frames_suma_el_microfono_y_acota() {
        let system = vec![0.5, -0.5, 1.0, -1.0];
        let mic = vec![0.25, 0.5];
        let mut out = Vec::new();
        mix_frames(&system, 2, mic.into_iter(), &mut out);
        assert_eq!(out, vec![0.75, -0.25, 1.0, -0.5]);
    }

    #[test]
    fn mic_mixer_entrega_en_orden_y_silencia_al_vaciarse() {
        let mixer = MicMixer::new(48_000);
        mixer.push(&[0.1, 0.2, 0.3]);
        assert_eq!(mixer.pull(), 0.1);
        assert_eq!(mixer.pull(), 0.2);
        assert_eq!(mixer.pull(), 0.3);
        assert_eq!(mixer.pull(), 0.0);
    }

    #[test]
    fn mic_mixer_descarta_lo_que_sobra() {
        let mixer = MicMixer::new(48_000);
        let exceso: Vec<f32> = (0..200_000).map(|i| i as f32).collect();
        mixer.push(&exceso);
        // Con el tope de 2 s a 48 kHz (96000 muestras) se descartan las más
        // antiguas: lo último que se entrega es la última muestra del bloque.
        let mut last = 0.0;
        for _ in 0..mixer.max_len {
            last = mixer.pull();
        }
        assert_eq!(last, 199_999.0);
        // Ya no queda nada en la cola.
        assert_eq!(mixer.pull(), 0.0);
    }
}
