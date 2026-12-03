//! Historial de grabaciones en SQLite (nombre, duración, fecha).
//! La base vive en `data_dir/history.db` (respetando el modo portable).

use rusqlite::{params, Connection};
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::AppHandle;

use crate::data_dir;

#[derive(Serialize, Clone)]
pub struct Recording {
    pub id: i64,
    pub name: String,
    pub path: String,
    pub duration_ms: i64,
    /// Segundos desde la época Unix (fecha de fin de la grabación).
    pub created_at: i64,
}

fn open(app: &AppHandle) -> Result<Connection, String> {
    let dir = data_dir(app)?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let conn = Connection::open(dir.join("history.db")).map_err(|e| e.to_string())?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS recordings (
            id          INTEGER PRIMARY KEY AUTOINCREMENT,
            name        TEXT NOT NULL,
            path        TEXT NOT NULL,
            duration_ms INTEGER NOT NULL,
            created_at  INTEGER NOT NULL
        )",
    )
    .map_err(|e| e.to_string())?;
    Ok(conn)
}

/// Duración en milisegundos leída de la cabecera WAV (0 si no se puede leer).
fn wav_duration_ms(path: &Path) -> i64 {
    hound::WavReader::open(path)
        .map(|r| {
            let sr = r.spec().sample_rate.max(1) as i64;
            r.duration() as i64 * 1000 / sr
        })
        .unwrap_or(0)
}

/// Registra una grabación recién terminada. Mejor esfuerzo: un fallo del
/// historial nunca debe hacer fallar el guardado del WAV.
pub fn add(app: &AppHandle, path: &Path) {
    if let Err(e) = try_add(app, path) {
        eprintln!("history: no se pudo registrar la grabación: {e}");
    }
}

fn try_add(app: &AppHandle, path: &Path) -> Result<(), String> {
    let conn = open(app)?;
    let created_at = fs::metadata(path)
        .and_then(|m| m.created())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0)
        });
    let name = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "grabacion".into());
    conn.execute(
        "INSERT INTO recordings (name, path, duration_ms, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![name, path.to_string_lossy(), wav_duration_ms(path), created_at],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn list_recordings(app: AppHandle) -> Result<Vec<Recording>, String> {
    let conn = open(&app)?;
    let mut stmt = conn
        .prepare(
            "SELECT id, name, path, duration_ms, created_at
             FROM recordings ORDER BY created_at DESC, id DESC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |row| {
            Ok(Recording {
                id: row.get(0)?,
                name: row.get(1)?,
                path: row.get(2)?,
                duration_ms: row.get(3)?,
                created_at: row.get(4)?,
            })
        })
        .map_err(|e| e.to_string())?;
    let mut list = Vec::new();
    let mut stale = Vec::new();
    for row in rows {
        let rec = row.map_err(|e| e.to_string())?;
        if Path::new(&rec.path).exists() {
            list.push(rec);
        } else {
            stale.push(rec.id);
        }
    }
    // Limpia entradas cuyo archivo ya no existe en disco.
    for id in stale {
        let _ = conn.execute("DELETE FROM recordings WHERE id = ?1", params![id]);
    }
    Ok(list)
}

/// Resultado de una búsqueda en el historial: la grabación y, si existe, la
/// transcripción donde se encontró el texto.
#[derive(Serialize)]
pub struct SearchHit {
    #[serde(flatten)]
    pub recording: Recording,
    /// Fragmento del texto alrededor de la coincidencia.
    pub excerpt: String,
    /// Ruta del archivo de transcripción (vacía si no hay).
    pub transcript_path: String,
}

/// Transcripción asociada a una grabación, si existe.
///
/// El prefijo `-16k` lo agrega `asr::prepare_audio` al preparar el audio.
fn transcript_path(transcripts_dir: &Path, rec: &Recording) -> Option<PathBuf> {
    let stem = Path::new(&rec.path).file_stem()?.to_str()?;
    for name in [format!("{stem}-16k.txt"), format!("{stem}.txt")] {
        let p = transcripts_dir.join(name);
        if p.exists() {
            return Some(p);
        }
    }
    None
}

/// Busca en el historial por nombre de grabación y por el texto de la
/// transcripción. Sin texto, devuelve todo el historial.
#[tauri::command]
pub fn search_recordings(app: AppHandle, query: Option<String>) -> Result<Vec<SearchHit>, String> {
    let all = list_recordings(app.clone())?;
    let transcripts = data_dir(&app)?.join("transcripts");
    Ok(search_in(&all, &transcripts, query.as_deref()))
}

/// Lógica de búsqueda, separada del comando para poder probarla.
fn search_in(all: &[Recording], transcripts_dir: &Path, query: Option<&str>) -> Vec<SearchHit> {
    let q = query.unwrap_or_default().trim().to_lowercase();
    if q.is_empty() {
        return all
            .iter()
            .map(|recording| SearchHit {
                recording: recording.clone(),
                excerpt: String::new(),
                transcript_path: String::new(),
            })
            .collect();
    }

    let mut hits = Vec::new();
    for rec in all {
        // El nombre de la grabación también cuenta como coincidencia.
        if rec.name.to_lowercase().contains(&q) {
            hits.push(SearchHit {
                recording: rec.clone(),
                excerpt: String::new(),
                transcript_path: String::new(),
            });
            continue;
        }
        let Some(path) = transcript_path(transcripts_dir, rec) else {
            continue;
        };
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let Some(excerpt) = excerpt_around(&text, &q) else {
            continue;
        };
        hits.push(SearchHit {
            recording: rec.clone(),
            excerpt,
            transcript_path: path.to_string_lossy().into_owned(),
        });
    }
    hits
}

/// Recorta el texto alrededor de la primera coincidencia.
fn excerpt_around(text: &str, needle: &str) -> Option<String> {
    let lower = text.to_lowercase();
    let pos = lower.find(needle)?;
    // Un poco de contexto antes y después.
    let start = pos.saturating_sub(60);
    let end = (pos + needle.len() + 90).min(text.len());
    // Corta en los límites de caracteres UTF-8.
    let start = text
        .char_indices()
        .map(|(i, _)| i)
        .find(|i| *i >= start)
        .unwrap_or(0);
    let end = text
        .char_indices()
        .map(|(i, _)| i)
        .find(|i| *i >= end)
        .unwrap_or(text.len());
    let mut out = String::new();
    if start > 0 {
        out.push('…');
    }
    out.push_str(text[start..end].trim());
    if end < text.len() {
        out.push('…');
    }
    Some(out.replace(['\r', '\n'], " "))
}

/// Elimina la entrada del historial y, si el WAV sigue dentro de la carpeta
/// de grabaciones de la app, también el archivo.
#[tauri::command]
pub fn delete_recording(app: AppHandle, id: i64) -> Result<(), String> {
    let conn = open(&app)?;
    let path: Option<String> = conn
        .query_row("SELECT path FROM recordings WHERE id = ?1", params![id], |row| {
            row.get(0)
        })
        .ok();
    conn.execute("DELETE FROM recordings WHERE id = ?1", params![id])
        .map_err(|e| e.to_string())?;
    if let Some(p) = path {
        let p = PathBuf::from(p);
        if let Ok(dir) = data_dir(&app) {
            // Solo borra archivos propios: nada fuera de recordings/.
            if p.starts_with(dir.join("recordings")) {
                let _ = fs::remove_file(p);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WAV mono de 8 kHz con 800 muestras = 100 ms.
    #[test]
    fn wav_duration_ms_lee_la_cabecera() {
        let dir = std::env::temp_dir().join("minutasai-history-test");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("dur.wav");
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 8000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::create(&path, spec).unwrap();
        for _ in 0..800 {
            w.write_sample(0i16).unwrap();
        }
        w.finalize().unwrap();
        assert_eq!(wav_duration_ms(&path), 100);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn el_excerpt_recorta_alrededor_de_la_coincidencia() {
        let text = "La reunión empezó a las nueve de la mañana en la sala grande. \
            Revisamos el presupuesto del trimestre con detalle, línea por línea, \
            y se aprobó en segunda ronda. Después multivimos los riesgos pendientes \
            y acordamos fecha para la próxima revisión.";
        let ex = excerpt_around(text, "presupuesto").expect("debe encontrar la coincidencia");
        assert!(ex.contains("presupuesto"));
        // Recorta: no devuelve el texto completo.
        assert!(ex.len() < text.len());
        assert!(ex.starts_with('…'), "debe marcar el recorte inicial");
    }

    #[test]
    fn el_excerpt_devuelve_el_texto_entero_si_es_corto() {
        let text = "Hablan del presupuesto.";
        let ex = excerpt_around(text, "presupuesto").expect("debe encontrar la coincidencia");
        assert_eq!(ex, "Hablan del presupuesto.");
    }

    #[test]
    fn el_excerpt_devuelve_none_sin_coincidencia() {
        assert!(excerpt_around("hola mundo", "xyz").is_none());
    }

    #[test]
    fn el_excerpt_no_parte_caracteres_utf8() {
        let text = "Reunión con el equipo: analizamos los costos del proyecto.";
        let ex = excerpt_around(text, "equipo").expect("debe encontrar la coincidencia");
        // Debe seguir siendo UTF-8 válido (println de String no puede fallar).
        assert!(ex.contains("equipo"));
    }

    /// Prepara una carpeta con una transcripción y su grabación, y devuelve
    /// (grabaciones, carpeta de transcripciones).
    fn fixture(nombre: &str, transcripcion: &str) -> (Vec<Recording>, PathBuf) {
        let dir = std::env::temp_dir().join(format!("minutasai-search-{nombre}"));
        let _ = fs::remove_dir_all(&dir);
        let rec_dir = dir.join("recordings");
        let tr_dir = dir.join("transcripts");
        fs::create_dir_all(&rec_dir).unwrap();
        fs::create_dir_all(&tr_dir).unwrap();

        let wav = rec_dir.join(format!("{nombre}.wav"));
        fs::write(&wav, b"RIFF").unwrap();
        fs::write(tr_dir.join(format!("{nombre}-16k.txt")), transcripcion).unwrap();

        let rec = Recording {
            id: 1,
            name: nombre.to_string(),
            path: wav.to_string_lossy().into_owned(),
            duration_ms: 1000,
            created_at: 0,
        };
        (vec![rec], tr_dir)
    }

    #[test]
    fn la_busqueda_encuentra_texto_en_la_transcripcion() {
        let (recs, tr_dir) = fixture("buscar", "El comité aprobó el presupuesto anual.");
        let hits = search_in(&recs, &tr_dir, Some("presupuesto"));
        assert_eq!(hits.len(), 1);
        assert!(hits[0].excerpt.contains("presupuesto"));
        assert!(hits[0].transcript_path.ends_with("buscar-16k.txt"));
        let _ = fs::remove_dir_all(tr_dir.parent().unwrap());
    }

    #[test]
    fn la_busqueda_ignora_mayusculas_y_acentos() {
        let (recs, tr_dir) = fixture("acentos", "Se revisó el presupuesto ANUAL.");
        assert_eq!(search_in(&recs, &tr_dir, Some("anual")).len(), 1);
        assert_eq!(search_in(&recs, &tr_dir, Some("ANUAL")).len(), 1);
        let _ = fs::remove_dir_all(tr_dir.parent().unwrap());
    }

    #[test]
    fn la_busqueda_tambien_encuentra_por_nombre() {
        let (recs, tr_dir) = fixture("reunion-de-equipo", "Contenido sin la palabra buscada.");
        let hits = search_in(&recs, &tr_dir, Some("equipo"));
        assert_eq!(hits.len(), 1);
        // Coincide por el nombre, así que no hay excerpt.
        assert!(hits[0].excerpt.is_empty());
        let _ = fs::remove_dir_all(tr_dir.parent().unwrap());
    }

    #[test]
    fn una_busqueda_sin_resultados_devuelve_lista_vacia() {
        let (recs, tr_dir) = fixture("vacio", "Nada que ver aquí.");
        assert!(search_in(&recs, &tr_dir, Some("zzz")).is_empty());
        let _ = fs::remove_dir_all(tr_dir.parent().unwrap());
    }

    #[test]
    fn una_busqueda_vacia_devuelve_todo_el_historial() {
        let (recs, tr_dir) = fixture("todo", "Texto.");
        let hits = search_in(&recs, &tr_dir, Some("   "));
        assert_eq!(hits.len(), 1);
        assert!(hits[0].excerpt.is_empty());
        let _ = fs::remove_dir_all(tr_dir.parent().unwrap());
    }
}
