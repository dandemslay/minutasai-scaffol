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

#[derive(Serialize)]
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
}
