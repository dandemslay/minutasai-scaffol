use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::{
    fs::File,
    io::BufWriter,
    path::PathBuf,
    sync::{mpsc, Arc, Mutex},
    thread::JoinHandle,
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
            .map_err(|_| "El hilo de audio falló".to_string())??;
        Ok(self.path.to_string_lossy().into_owned())
    }
}

pub fn start(path: PathBuf) -> Result<Recorder, String> {
    let (stop_tx, stop_rx) = mpsc::channel::<()>();
    let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
    let p = path.clone();
    // cpal::Stream no es Send: vive y muere dentro de este hilo.
    let handle = std::thread::spawn(move || run(p, stop_rx, ready_tx));
    ready_rx.recv().map_err(|e| e.to_string())??;
    Ok(Recorder { stop_tx, handle, path })
}

fn run(
    path: PathBuf,
    stop_rx: mpsc::Receiver<()>,
    ready_tx: mpsc::Sender<Result<(), String>>,
) -> Result<(), String> {
    let (stream, writer) = match build(&path) {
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

fn build(path: &PathBuf) -> Result<(cpal::Stream, Wav), String> {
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

    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => device.build_input_stream(
            &supported.clone().into(),
            move |data: &[f32], _| push(&w, data, |s| (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16),
            err_fn,
            None,
        ),
        cpal::SampleFormat::I16 => device.build_input_stream(
            &supported.clone().into(),
            move |data: &[i16], _| push(&w, data, |s| s),
            err_fn,
            None,
        ),
        other => return Err(format!("Formato de muestra no soportado: {other:?}")),
    }
    .map_err(|e| e.to_string())?;

    stream.play().map_err(|e| e.to_string())?;
    Ok((stream, writer))
}
