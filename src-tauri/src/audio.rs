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
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter};

use crate::errors::{
    self, AUDIO_THREAD_FAILED, NO_INPUT_DEVICE, NO_OUTPUT_DEVICE, UNSUPPORTED_FORMAT,
    UNSUPPORTED_MIC_FORMAT,
};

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

/// Formato con el que se creó el WAV. No cambia aunque a mitad de la
/// grabación se cambie el dispositivo de salida.
#[derive(Clone, Copy)]
struct WavFormat {
    channels: u16,
    sample_rate: u32,
}

/// Convierte el audio del dispositivo al formato del WAV.
///
/// Si el usuario cambia de dispositivo de salida a mitad de la grabación, el
/// nuevo dispositivo puede tener otra frecuencia de muestreo o distinto número
/// de canales. Sin esta conversión el WAV quedaría inconsistente.
struct FormatConverter {
    dst_channels: usize,
    /// Un remuestreador por canal de origen.
    resamplers: Vec<Resampler>,
    /// Muestras ya remuestreadas de cada canal de origen.
    channel_bufs: Vec<Vec<f32>>,
}

impl FormatConverter {
    fn new(dst: WavFormat, src_channels: u16, src_rate: u32) -> Self {
        let src_channels = src_channels.max(1) as usize;
        Self {
            dst_channels: dst.channels.max(1) as usize,
            resamplers: (0..src_channels)
                .map(|_| Resampler::new(src_rate, dst.sample_rate))
                .collect(),
            channel_bufs: (0..src_channels).map(|_| Vec::new()).collect(),
        }
    }

    /// Convierte un bloque intercalado del dispositivo a muestras f32 en el
    /// formato del WAV.
    fn convert(&mut self, src: &[f32], src_channels: usize, out: &mut Vec<f32>) {
        let src_channels = src_channels.max(1);
        let frames = src.len() / src_channels;
        // 1. Remuestrear cada canal por separado.
        for c in 0..self.resamplers.len() {
            let buf = &mut self.channel_bufs[c];
            buf.clear();
            for f in 0..frames {
                let s = src.get(f * src_channels + c).copied().unwrap_or(0.0);
                self.resamplers[c].push_sample(s, buf);
            }
        }
        // 2. Intercalar en el número de canales del WAV.
        let n = self
            .channel_bufs
            .iter()
            .map(|b| b.len())
            .min()
            .unwrap_or(0);
        out.clear();
        out.reserve(n * self.dst_channels);
        for i in 0..n {
            if self.dst_channels == 1 {
                // A mono: promedio de todos los canales de origen.
                let sum: f32 = self.channel_bufs.iter().map(|b| b[i]).sum();
                out.push(sum / self.channel_bufs.len() as f32);
            } else {
                for d in 0..self.dst_channels {
                    // Si el origen tiene menos canales, se repite el último.
                    let c = d.min(self.channel_bufs.len() - 1);
                    out.push(self.channel_bufs[c][i]);
                }
            }
        }
    }
}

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
}

impl Resampler {
    fn new(in_rate: u32, out_rate: u32) -> Self {
        Self {
            ratio: in_rate as f64 / out_rate.max(1) as f64,
            pos: 0.0,
            pending: VecDeque::new(),
            base: 0,
        }
    }

    /// Agrega una muestra de entrada y deja en `out` las muestras de salida
    /// que ya se pueden calcular (hace falta la siguiente para interpolar).
    fn push_sample(&mut self, sample: f32, out: &mut Vec<f32>) {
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
            out.push(a + (b - a) * f);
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

/// Cola con el audio del micrófono, ya remuestreado a la frecuencia del WAV.
/// El callback de loopback consume una muestra por frame.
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
    match run_inner(&path, &stop_rx, &ready_tx, &app, with_mic) {
        Ok(()) => Ok(()),
        Err(e) => {
            // No dejamos un WAV vacío por medio.
            let _ = std::fs::remove_file(&path);
            Err(e)
        }
    }
}

fn run_inner(
    path: &PathBuf,
    stop_rx: &mpsc::Receiver<()>,
    ready_tx: &mpsc::Sender<Result<(), String>>,
    app: &AppHandle,
    with_mic: bool,
) -> Result<(), String> {
    let host = cpal::default_host();
    // En Windows (WASAPI), abrir un dispositivo de SALIDA como entrada
    // activa el modo loopback: captura lo que suena por los parlantes.
    let device = host
        .default_output_device()
        .ok_or_else(|| errors::err(NO_OUTPUT_DEVICE, "No hay dispositivo de salida de audio"))?;
    let supported = device.default_output_config().map_err(|e| e.to_string())?;

    // El formato del WAV queda fijo durante toda la grabación.
    let wav_format = WavFormat {
        channels: supported.channels(),
        sample_rate: supported.sample_rate().0,
    };
    let spec = hound::WavSpec {
        channels: wav_format.channels,
        sample_rate: wav_format.sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let writer: Wav = Arc::new(Mutex::new(Some(
        hound::WavWriter::create(path, spec).map_err(|e| e.to_string())?,
    )));
    let level = Arc::new(LevelReporter::new(app.clone()));

    // Micrófono (opcional): se prepara antes del loopback para no perder
    // las primeras muestras.
    let mixer = with_mic.then(|| Arc::new(MicMixer::new(wav_format.sample_rate)));
    let mut mic_stream = match &mixer {
        Some(mixer) => Some(build_mic(&host, mixer, wav_format, app)?),
        None => None,
    };

    // Stream de loopback del audio del sistema (también escribe el WAV).
    let mut system = build_loopback(&device, &supported, &writer, &level, &mixer, wav_format)?;
    let _ = ready_tx.send(Ok(()));

    // Vigilancia: si el usuario cambia de dispositivo de salida, se reabre
    // el loopback sobre el nuevo para no seguir capturando el viejo.
    let mut current = device_name(&device);
    loop {
        match stop_rx.recv_timeout(Duration::from_millis(400)) {
            Ok(()) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        let Some(new_device) = host.default_output_device() else {
            continue;
        };
        let name = device_name(&new_device);
        if name == current {
            continue;
        }
        let Ok(new_config) = new_device.default_output_config() else {
            continue;
        };
        // Se construye el stream nuevo antes de tirar el viejo: si falla,
        // la grabación sigue con el dispositivo anterior.
        match build_loopback(
            &new_device,
            &new_config,
            &writer,
            &level,
            &mixer,
            wav_format,
        ) {
            Ok(new_stream) => {
                let _ = std::mem::replace(&mut system, new_stream);
                current = name;
                let _ = app.emit("recording-device-changed", device_name(&new_device));
            }
            Err(e) => {
                eprintln!("No se pudo cambiar de dispositivo de salida: {e}");
            }
        }
    }

    drop(system);
    drop(mic_stream.take());
    if let Some(w) = writer.lock().map_err(|e| e.to_string())?.take() {
        w.finalize().map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn device_name(device: &cpal::Device) -> Option<String> {
    device.name().ok()
}

/// Prepara el stream de loopback sobre un dispositivo de salida.
fn build_loopback(
    device: &cpal::Device,
    supported: &cpal::SupportedStreamConfig,
    writer: &Wav,
    level: &Arc<LevelReporter>,
    mixer: &Option<Arc<MicMixer>>,
    wav_format: WavFormat,
) -> Result<cpal::Stream, String> {
    let err_fn = |e| eprintln!("Error en el stream de audio: {e}");
    let channels = supported.channels().max(1) as usize;
    let dst_channels = wav_format.channels.max(1) as usize;

    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => {
            let writer = writer.clone();
            let level = level.clone();
            let mixer = mixer.clone();
            let mut converter =
                FormatConverter::new(wav_format, supported.channels(), supported.sample_rate().0);
            let mut buffer: Vec<f32> = Vec::new();
            let mut mixed: Vec<f32> = Vec::new();
            device.build_input_stream(
                &supported.clone().into(),
                move |data: &[f32], _| {
                    converter.convert(data, channels, &mut buffer);
                    let out = match &mixer {
                        None => {
                            level.report(peak_f32(&buffer));
                            &buffer
                        }
                        Some(mixer) => {
                            let frames = buffer.len() / dst_channels;
                            let mic = (0..frames).map(|_| mixer.pull());
                            mix_frames(&buffer, dst_channels, mic, &mut mixed);
                            level.report(peak_f32(&mixed));
                            &mixed
                        }
                    };
                    write_f32(&writer, out);
                },
                err_fn,
                None,
            )
        }
        cpal::SampleFormat::I16 => {
            let writer = writer.clone();
            let level = level.clone();
            let mixer = mixer.clone();
            let mut converter =
                FormatConverter::new(wav_format, supported.channels(), supported.sample_rate().0);
            let mut buffer: Vec<f32> = Vec::new();
            let mut mixed: Vec<f32> = Vec::new();
            let mut f32_data: Vec<f32> = Vec::new();
            device.build_input_stream(
                &supported.clone().into(),
                move |data: &[i16], _| {
                    f32_data.clear();
                    f32_data.extend(data.iter().map(|s| *s as f32 / 32768.0));
                    converter.convert(&f32_data, channels, &mut buffer);
                    let out = match &mixer {
                        None => {
                            level.report(peak_i16(data));
                            &buffer
                        }
                        Some(mixer) => {
                            let frames = buffer.len() / dst_channels;
                            let mic = (0..frames).map(|_| mixer.pull());
                            mix_frames(&buffer, dst_channels, mic, &mut mixed);
                            level.report(peak_f32(&mixed));
                            &mixed
                        }
                    };
                    write_f32(&writer, out);
                },
                err_fn,
                None,
            )
        }
        other => return Err(errors::err(UNSUPPORTED_FORMAT, format!("Formato de muestra no soportado: {other:?}"))),
    }
    .map_err(|e| e.to_string())?;

    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}

/// Prepara el stream del micrófono y lo deja encolando su audio ya
/// remuestreado a la frecuencia del WAV.
fn build_mic(
    host: &cpal::Host,
    mixer: &Arc<MicMixer>,
    wav_format: WavFormat,
    app: &AppHandle,
) -> Result<cpal::Stream, String> {
    let err_fn = |e| eprintln!("Error en el stream del micrófono: {e}");
    let mic_device = host
        .default_input_device()
        .ok_or_else(|| errors::err(NO_INPUT_DEVICE, "No hay dispositivo de entrada de audio (micrófono)"))?;
    let mic_config = mic_device.default_input_config().map_err(|e| e.to_string())?;
    let mic_channels = mic_config.channels().max(1) as usize;
    let resampler = Arc::new(Mutex::new(Resampler::new(
        mic_config.sample_rate().0,
        wav_format.sample_rate,
    )));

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
    let _ = app;
    Ok(stream)
}

/// Escribe muestras f32 en el WAV (16 bits con signo).
fn write_f32(writer: &Wav, samples: &[f32]) {
    if let Ok(mut guard) = writer.lock() {
        if let Some(w) = guard.as_mut() {
            for s in samples {
                let _ = w.write_sample((s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16);
            }
        }
    }
}

/// Convierte el bloque del micrófono a mono, lo remuestrea a la frecuencia
/// del WAV y lo encola para mezclarlo. Reutiliza buffers: el callback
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
        for s in mono.iter() {
            r.push_sample(*s, scratch);
        }
        mixer.push(scratch);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// Convierte un bloque completo (usado solo en las pruebas).
    fn process(r: &mut Resampler, input: &[f32]) -> Vec<f32> {
        let mut out = Vec::new();
        for s in input {
            r.push_sample(*s, &mut out);
        }
        out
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

    #[test]
    fn el_conversor_mantiene_el_formato_del_wav() {
        // Origen estéreo a 44,1 kHz; el WAV es mono a 48 kHz.
        let dst = WavFormat {
            channels: 1,
            sample_rate: 48_000,
        };
        let mut c = FormatConverter::new(dst, 2, 44_100);
        // 441 frames estéreo = 882 muestras intercaladas.
        let src: Vec<f32> = (0..882).map(|i| i as f32 / 1000.0).collect();
        let mut out = Vec::new();
        c.convert(&src, 2, &mut out);
        // Subir de 44,1 a 48 kHz da más muestras que los frames de entrada.
        let expected = 441.0 * 48_000.0 / 44_100.0;
        assert!(
            (out.len() as f64 - expected).abs() < 2.0,
            "salieron {} muestras, se esperaban ~{expected}",
            out.len()
        );
        assert!(out.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn el_conversor_replica_canales_si_faltan() {
        // Origen mono; el WAV es estéreo: se repite el mismo canal.
        let dst = WavFormat {
            channels: 2,
            sample_rate: 48_000,
        };
        let mut c = FormatConverter::new(dst, 1, 48_000);
        let src = vec![0.25f32, 0.5, 0.75];
        let mut out = Vec::new();
        c.convert(&src, 1, &mut out);
        assert_eq!(out.len() % 2, 0);
        // Primer par: mismo valor en los dos canales.
        assert!((out[0] - out[1]).abs() < 1e-6);
    }

    /// El pipeline completo (convertir → mezclar → escribir) debe dejar un WAV
    /// válido con el formato declarado, aunque el dispositivo de origen tenga
    /// otra frecuencia o distinto número de canales.
    #[test]
    fn el_pipeline_deja_un_wav_valido() {
        let dir = std::env::temp_dir().join("minutasai-audio-pipeline");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("pipeline.wav");

        let dst = WavFormat {
            channels: 2,
            sample_rate: 48_000,
        };
        let spec = hound::WavSpec {
            channels: dst.channels,
            sample_rate: dst.sample_rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let writer: Wav = Arc::new(Mutex::new(Some(
            hound::WavWriter::create(&path, spec).unwrap(),
        )));

        // Dispositivo de origen: mono a 44,1 kHz (otro formato).
        let mut converter = FormatConverter::new(dst, 1, 44_100);
        let mixer = MicMixer::new(dst.sample_rate);
        mixer.push(&[0.1; 2000]);

        let mut buffer = Vec::new();
        let mut mixed = Vec::new();
        for _ in 0..10 {
            let src: Vec<f32> = (0..441).map(|i| (i as f32 / 1000.0).sin()).collect();
            converter.convert(&src, 1, &mut buffer);
            let frames = buffer.len() / dst.channels as usize;
            let mic = (0..frames).map(|_| mixer.pull());
            mix_frames(&buffer, dst.channels as usize, mic, &mut mixed);
            write_f32(&writer, &mixed);
        }

        // Cierra el WAV y comprueba la cabecera.
        let mut guard = writer.lock().unwrap();
        guard.take().unwrap().finalize().unwrap();
        drop(guard);

        let reader = hound::WavReader::open(&path).unwrap();
        let s = reader.spec();
        assert_eq!(s.channels, 2);
        assert_eq!(s.sample_rate, 48_000);
        assert_eq!(s.bits_per_sample, 16);
        assert!(reader.duration() > 0, "el WAV debe tener audio");

        let _ = fs::remove_dir_all(&dir);
    }
}
