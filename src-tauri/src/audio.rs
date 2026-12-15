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
use crate::errors::{
    self, AUDIO_THREAD_FAILED, MIC_DEVICE_NOT_FOUND, MIC_OPEN_FAILED, NO_INPUT_DEVICE,
    NO_OUTPUT_DEVICE, UNSUPPORTED_FORMAT, UNSUPPORTED_MIC_FORMAT,
};

/// Destino de los avisos del grabador.
///
/// El módulo de audio no depende de Tauri: quien lo usa decide a dónde van
/// los eventos. Así las pruebas pueden ejercitar el grabador sin arrastrar la
/// cadena de ventanas de Windows, que en MSVC necesita el manifest de Common
/// Controls v6 (sin él el proceso de pruebas ni arranca).
pub trait EventSink: Send + Sync {
    /// Nivel de audio actual, de 0 a 1.
    fn level(&self, peak: f32);
    /// Aviso con un mensaje de texto para la interfaz.
    fn message(&self, event: &str, text: String);
}

/// Sumidero que descarta los avisos (se usa en las pruebas).
#[cfg(test)]
pub struct NullSink;

#[cfg(test)]
impl EventSink for NullSink {
    fn level(&self, _peak: f32) {}
    fn message(&self, _event: &str, _text: String) {}
}

/// Valor que envía la interfaz para pedir todos los dispositivos de entrada.
const MIC_ALL: &str = "@all";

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
    sink: Arc<dyn EventSink>,
    last_ms: AtomicU64,
}

impl LevelReporter {
    fn new(sink: Arc<dyn EventSink>) -> Self {
        Self {
            sink,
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
            self.sink.level((peak.clamp(0.0, 1.0) * 100.0).round() / 100.0);
        }
    }
}

pub fn start(
    path: PathBuf,
    sink: Arc<dyn EventSink>,
    with_mic: bool,
    mic_device: Option<String>,
) -> Result<Recorder, String> {
    let (stop_tx, stop_rx) = mpsc::channel::<()>();
    let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
    let p = path.clone();
    // cpal::Stream no es Send: vive y muere dentro de este hilo.
    let handle = std::thread::spawn(move || run(p, stop_rx, ready_tx, sink, with_mic, mic_device));
    await_ready(ready_rx)?;
    Ok(Recorder { stop_tx, handle, path })
}

/// Espera a que el hilo de audio confirme que está listo (o que falló).
///
/// Si el hilo muere sin avisar (p. ej. un pánico), el error debe llevar
/// código traducible: un `RecvError` en crudo se mostraría en inglés.
fn await_ready(ready_rx: mpsc::Receiver<Result<(), String>>) -> Result<(), String> {
    ready_rx
        .recv()
        .map_err(|_| errors::err(AUDIO_THREAD_FAILED, "El hilo de audio terminó sin iniciar"))??;
    Ok(())
}

fn run(
    path: PathBuf,
    stop_rx: mpsc::Receiver<()>,
    ready_tx: mpsc::Sender<Result<(), String>>,
    sink: Arc<dyn EventSink>,
    with_mic: bool,
    mic_device: Option<String>,
) -> Result<(), String> {
    let result = run_inner(&path, &stop_rx, &ready_tx, &sink, with_mic, mic_device.as_deref());
    if let Err(e) = &result {
        // No dejamos un WAV vacío por medio. El borrado va ANTES del aviso:
        // si fuera después, quien reciba el error podría encontrar todavía
        // el archivo en disco (y la interfaz mostraría una grabación rota).
        let _ = std::fs::remove_file(&path);
        // Si el fallo ocurre antes de enviar `Ok` (p. ej. al abrir el
        // micrófono), el error real viaja por el mismo canal: sin esto
        // start() solo vería "receiving on a closed channel" y el motivo
        // verdadero se perdía.
        let _ = ready_tx.send(Err(e.clone()));
    }
    result
}

fn run_inner(
    path: &PathBuf,
    stop_rx: &mpsc::Receiver<()>,
    ready_tx: &mpsc::Sender<Result<(), String>>,
    sink: &Arc<dyn EventSink>,
    with_mic: bool,
    mic_device: Option<&str>,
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
    let level = Arc::new(LevelReporter::new(sink.clone()));

    // Micrófono (opcional): se prepara antes del loopback para no perder
    // las primeras muestras. Si el micrófono pedido no está disponible
    // (sin entrada, ocupado, formato no soportado), `build_mic` devuelve el
    // error y NO se graba: la interfaz lo muestra y el usuario puede
    // desactivar el micrófono y reintentar.
    let mixer = with_mic.then(|| Arc::new(MicMixer::new(wav_format.sample_rate)));
    let mic_streams = match &mixer {
        Some(mixer) => build_mic(&host, mixer, wav_format, sink, mic_device)?,
        None => Vec::new(),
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
                sink.message(
                    "recording-device-changed",
                    device_name(&new_device).unwrap_or_default(),
                );
            }
            Err(e) => {
                eprintln!("No se pudo cambiar de dispositivo de salida: {e}");
            }
        }
    }

    // Los streams del micrófono deben vivir hasta el final de la grabación.
    drop(system);
    drop(mic_streams);
    if let Some(w) = writer.lock().map_err(|e| e.to_string())?.take() {
        w.finalize().map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn device_name(device: &cpal::Device) -> Option<String> {
    device.name().ok()
}

/// Nombres de los dispositivos de entrada (micrófonos) disponibles.
///
/// La interfaz los muestra en un desplegable para que el usuario elija cuál
/// grabar (o todos a la vez).
pub fn list_input_devices() -> Vec<String> {
    let host = cpal::default_host();
    let mut names: Vec<String> = match host.input_devices() {
        Ok(devices) => devices.filter_map(|d| d.name().ok()).collect(),
        Err(_) => Vec::new(),
    };
    names.sort();
    names.dedup();
    names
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

/// Construye los streams de captura del micrófono y los deja encolando su
/// audio ya remuestreado a la frecuencia del WAV.
///
/// `selection` puede ser:
/// * `None`: el micrófono por defecto del sistema;
/// * el nombre de un dispositivo concreto (lo pasa la interfaz tal cual);
/// * [`MIC_ALL`]: todos los dispositivos de entrada, mezclados a la vez.
///
/// Si el micrófono pedido no está disponible (sin entradas, ocupado o con
/// formato no soportado) se devuelve un error y NO se inicia la grabación:
/// así el usuario ve el motivo real y puede desactivar el micrófono y
/// reintentar.
/// Diagnóstico para el error `no_input_device`: qué endpoints de audio ve
/// el sistema. En una VM/VDI con audio remoto suele haber salidas ("Remote
/// Audio") pero ninguna entrada si el cliente no regraba el micrófono; el
/// detalle lo deja claro de un vistazo para quien tenga que depurarlo.
fn endpoints_diag(host: &cpal::Host) -> String {
    fn collect_names(
        devs: Result<impl Iterator<Item = cpal::Device>, cpal::DevicesError>,
    ) -> Vec<String> {
        devs.map(|it| it.filter_map(|d| d.name().ok()).collect())
            .unwrap_or_default()
    }
    let inputs = collect_names(host.input_devices());
    let outputs = collect_names(host.output_devices());
    fmt_endpoints(&inputs, &outputs)
}

/// Formatea el resumen de endpoints (puro, para poderlo probar).
///
/// Neutro a propósito: el prefijo del error ya lo traduce la interfaz y los
/// nombres de dispositivo son los del sistema, así el detalle sirve igual en
/// español que en inglés. Ejemplo: `in=0; out=1 [Speakers (Remote Audio)]`.
fn fmt_endpoints(inputs: &[String], outputs: &[String]) -> String {
    let part = |label: &str, names: &[String]| {
        if names.is_empty() {
            format!("{label}={}", names.len())
        } else {
            format!("{label}={} [{}]", names.len(), names.join(", "))
        }
    };
    format!(
        "{}; {}",
        part("in", inputs),
        part("out", outputs)
    )
}

fn build_mic(
    host: &cpal::Host,
    mixer: &Arc<MicMixer>,
    wav_format: WavFormat,
    sink: &Arc<dyn EventSink>,
    selection: Option<&str>,
) -> Result<Vec<cpal::Stream>, String> {
    let mut devices = host.input_devices().map_err(|e| {
        errors::err(NO_INPUT_DEVICE, format!("{e}; {}", endpoints_diag(host)))
    })?;

    let targets: Vec<cpal::Device> = match selection {
        // Todos los dispositivos de entrada (mezcla).
        Some(MIC_ALL) => devices.collect(),
        // Un dispositivo concreto: si no está (o se desconectó), error claro.
        Some(name) => vec![devices
            .find(|d| d.name().ok().as_deref() == Some(name))
            .ok_or_else(|| errors::err(MIC_DEVICE_NOT_FOUND, name))?],
        // Por defecto: el micrófono que elija el sistema.
        None => vec![host
            .default_input_device()
            .ok_or_else(|| errors::err(NO_INPUT_DEVICE, endpoints_diag(host)))?],
    };
    if targets.is_empty() {
        return Err(errors::err(NO_INPUT_DEVICE, endpoints_diag(host)));
    }

    // Con "todos" un dispositivo que falle no aborta la grabación entera.
    let multi = matches!(selection, Some(MIC_ALL));
    let mut streams = Vec::new();
    for device in targets {
        let supported = device
            .default_input_config()
            .map_err(|e| errors::err(MIC_OPEN_FAILED, &e.to_string()))?;
        let label = device.name().unwrap_or_else(|_| "micrófono".into());
        let built = mic_stream_for(&device, &supported, wav_format, mixer, sink, &label);
        match built {
            Ok(Some(stream)) => streams.push(stream),
            Ok(None) => {
                if !multi {
                    return Err(errors::err(
                        UNSUPPORTED_MIC_FORMAT,
                        format!("Formato no soportado: {:?}", supported.sample_format()),
                    ));
                }
            }
            Err(e) if multi => eprintln!("No se pudo abrir el micrófono «{label}»: {e}"),
            Err(e) => return Err(e),
        }
    }
    if streams.is_empty() {
        // Había dispositivos pero ninguno pudo abrirse (formato u ocupado).
        return Err(errors::err(
            NO_INPUT_DEVICE,
            format!("ninguno pudo abrirse; {}", endpoints_diag(host)),
        ));
    }
    Ok(streams)
}

/// Abre un stream de captura sobre `device` conectado al mezclador.
///
/// Devuelve `None` si el formato de muestras del dispositivo no está
/// soportado (los formatos habituales de WASAPI: f32, i16, u8, etc. sí lo
/// están).
fn mic_stream_for(
    device: &cpal::Device,
    supported: &cpal::SupportedStreamConfig,
    wav_format: WavFormat,
    mixer: &Arc<MicMixer>,
    sink: &Arc<dyn EventSink>,
    label: &str,
) -> Result<Option<cpal::Stream>, String> {
    // Cada formato de muestra necesita su propia instancia genérica.
    macro_rules! typed {
        ($t:ty) => {
            mic_stream_typed::<$t>(device, supported, wav_format, mixer, sink, label)?
        };
    }
    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => typed!(f32),
        cpal::SampleFormat::I16 => typed!(i16),
        cpal::SampleFormat::I32 => typed!(i32),
        cpal::SampleFormat::I8 => typed!(i8),
        cpal::SampleFormat::I64 => typed!(i64),
        cpal::SampleFormat::U16 => typed!(u16),
        cpal::SampleFormat::U32 => typed!(u32),
        cpal::SampleFormat::U8 => typed!(u8),
        cpal::SampleFormat::U64 => typed!(u64),
        cpal::SampleFormat::F64 => typed!(f64),
        other => {
            eprintln!("Micrófono «{label}»: formato {other:?} no soportado; se omite.");
            return Ok(None);
        }
    };
    Ok(Some(stream))
}

/// Crea el stream de captura para un tipo de muestra concreto, convirtiendo
/// a f32 mono y remuestreando antes de encolarlo al mezclador.
fn mic_stream_typed<T>(
    device: &cpal::Device,
    supported: &cpal::SupportedStreamConfig,
    wav_format: WavFormat,
    mixer: &Arc<MicMixer>,
    sink: &Arc<dyn EventSink>,
    label: &str,
) -> Result<cpal::Stream, String>
where
    T: cpal::SizedSample + Send + 'static,
    f32: cpal::FromSample<T>,
{
    let channels = supported.channels().max(1) as usize;
    let label = label.to_string();
    let sink = sink.clone();
    let mixer = mixer.clone();
    let err_fn = move |e: cpal::StreamError| {
        eprintln!("Error en el micrófono «{label}»: {e}");
        // Aviso con código traducible: el stream dejó de capturar.
        sink.message(
            "recording-error",
            format!("{MIC_OPEN_FAILED}: {e} (micrófono «{label}»)"),
        );
    };
    let mut resampler = Resampler::new(supported.sample_rate().0, wav_format.sample_rate);
    let mut f32_data: Vec<f32> = Vec::new();
    let mut mono: Vec<f32> = Vec::new();
    let mut scratch: Vec<f32> = Vec::new();
    let stream = device
        .build_input_stream(
            &supported.clone().into(),
            move |data: &[T], _| {
                f32_data.clear();
                f32_data.extend(data.iter().map(|s| s.to_sample::<f32>()));
                push_mono(
                    &f32_data,
                    channels,
                    &mut resampler,
                    &mixer,
                    &mut mono,
                    &mut scratch,
                );
            },
            err_fn,
            None,
        )
        .map_err(|e| errors::err(MIC_OPEN_FAILED, &e.to_string()))?;
    stream
        .play()
        .map_err(|e| errors::err(MIC_OPEN_FAILED, &e.to_string()))?;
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
    resampler: &mut Resampler,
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
    scratch.clear();
    for s in mono.iter() {
        resampler.push_sample(*s, scratch);
    }
    mixer.push(scratch);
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

    /// Regresión: si el micrófono pedido no existe, `start` debe devolver
    /// el código real (p. ej. `mic_device_not_found`) y no el mensaje
    /// "receiving on a closed channel" que se producía cuando el hilo moría
    /// sin enviar el error por el canal de aviso.
    #[test]
    fn start_reporta_el_error_real_del_micro_y_no_un_canal_cerrado() {
        let dir = std::env::temp_dir().join("minutasai-test-mic");
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("rec-test.wav");

        let result = start(
            path.clone(),
            Arc::new(NullSink),
            true,
            Some("mic-que-no-existe".into()),
        );
        let err = match result {
            Ok(_) => panic!("no debe iniciar grabación sin ese micrófono"),
            Err(e) => e,
        };

        assert!(
            !err.contains("closed channel"),
            "el error real se perdió: {err}"
        );
        // En una máquina sin dispositivo de salida el fallo ocurre antes,
        // pero siempre con un código traducible.
        let code = err.split(':').next().unwrap_or("");
        assert!(
            matches!(
                code,
                "mic_device_not_found" | "no_output_device" | "no_input_device"
            ),
            "se esperaba un código de error y llegó: {err}"
        );
        // No debe quedar un WAV vacío por medio.
        assert!(!path.exists(), "no debe quedar el WAV de la grabación fallida");
        let _ = fs::remove_file(&path);
    }

    /// Regresión: si el hilo de audio muere sin avisar, el error debe ser
    /// un código traducible y no el texto crudo de `RecvError`.
    #[test]
    fn un_canal_cerrado_se_traduce_en_codigo_de_error() {
        let (tx, rx) = mpsc::channel::<Result<(), String>>();
        drop(tx);
        let err = await_ready(rx).expect_err("el canal está cerrado");
        assert!(err.starts_with("audio_thread_failed: "), "llegó: {err}");
    }

    /// El detalle de `no_input_device` debe decir qué endpoints ve el
    /// sistema: en una VM con audio remoto aparece la salida "Remote Audio"
    /// y ninguna entrada, lo que indica que el cliente no regraba el micro.
    #[test]
    fn el_diagnostico_de_endpoints_lista_entradas_y_salidas() {
        let solo_salida = fmt_endpoints(&[], &["Speakers (Remote Audio)".into()]);
        assert_eq!(solo_salida, "in=0; out=1 [Speakers (Remote Audio)]");

        let con_micro = fmt_endpoints(&["Microphone (Realtek)".into()], &[]);
        assert_eq!(con_micro, "in=1 [Microphone (Realtek)]; out=0");

        let vacio = fmt_endpoints(&[], &[]);
        assert_eq!(vacio, "in=0; out=0");

        let varios = fmt_endpoints(
            &["Mic A".into(), "Mic B".into()],
            &["Speakers".into(), "HDMI".into()],
        );
        assert_eq!(varios, "in=2 [Mic A, Mic B]; out=2 [Speakers, HDMI]");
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
