pub mod asr;
mod audio;
mod errors;
mod export;
mod history;
pub mod llm;

use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::errors::{ALREADY_RECORDING, INVALID_ROLE_NAME, NO_RECORDING, err};

/// Puente entre el grabador de audio (que no depende de Tauri) y la
/// interfaz: traduce los avisos del audio a eventos de la aplicación.
struct TauriSink {
    app: AppHandle,
}

impl audio::EventSink for TauriSink {
    fn level(&self, peak: f32) {
        let _ = self.app.emit("audio-level", peak);
    }

    fn message(&self, event: &str, text: String) {
        let _ = self.app.emit(event, text);
    }
}

const DEFAULT_ROLES: [(&str, &str); 4] = [
    ("pm.md", include_str!("../../roles/pm.md")),
    ("tech-lead.md", include_str!("../../roles/tech-lead.md")),
    ("qa.md", include_str!("../../roles/qa.md")),
    ("ejecutivo.md", include_str!("../../roles/ejecutivo.md")),
];

#[derive(Default)]
struct AppState {
    recorder: Mutex<Option<audio::Recorder>>,
}

#[derive(Serialize)]
struct Role {
    file: String,
    id: String,
    name: String,
    content: String,
}

/// Modo portable: si existe `portable.flag` junto al .exe, todo se guarda en ./data.
pub(crate) fn data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if dir.join("portable.flag").exists() {
                return Ok(dir.join("data"));
            }
        }
    }
    app.path().app_data_dir().map_err(|e| e.to_string())
}

#[tauri::command]
fn start_recording(
    app: AppHandle,
    state: State<AppState>,
    with_mic: Option<bool>,
    mic_device: Option<String>,
) -> Result<String, String> {
    let mut slot = state.recorder.lock().map_err(|e| e.to_string())?;
    if slot.is_some() {
        return Err(err(ALREADY_RECORDING, "Ya hay una grabación en curso"));
    }
    let dir = data_dir(&app)?.join("recordings");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_secs();
    let path = dir.join(format!("rec-{ts}.wav"));
    // Si el micrófono pedido no está disponible, `audio::start` falla aquí
    // con un código traducible y NO se guarda ningún WAV: el usuario ve el
    // motivo y puede desactivar el micrófono y reintentar.
    *slot = Some(audio::start(
        path.clone(),
        std::sync::Arc::new(TauriSink { app: app.clone() }),
        with_mic.unwrap_or(false),
        mic_device,
    )?);
    Ok(path.to_string_lossy().into_owned())
}

/// Micrófonos detectados, para el desplegable de la interfaz.
#[tauri::command]
fn list_input_devices() -> Vec<String> {
    audio::list_input_devices()
}

#[tauri::command]
fn stop_recording(app: AppHandle, state: State<AppState>) -> Result<String, String> {
    let rec = state
        .recorder
        .lock()
        .map_err(|e| e.to_string())?
        .take()
        .ok_or_else(|| err(NO_RECORDING, "No hay una grabación en curso"))?;
    let path = rec.stop()?;
    history::add(&app, Path::new(&path));
    Ok(path)
}

/// Idioma de la interfaz ("es" o "en"). Va en su propio archivo porque
/// `llm::save_settings` reescribe settings.json completo.
fn lang_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(data_dir(app)?.join("lang.json"))
}

/// Lee el idioma guardado. Cadena vacía si el usuario nunca eligió uno.
fn read_lang(path: &Path) -> String {
    let Ok(raw) = fs::read_to_string(path) else {
        return String::new();
    };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return String::new();
    };
    v.get("lang")
        .and_then(|l| l.as_str())
        .unwrap_or_default()
        .to_string()
}

/// Guarda el idioma elegido.
fn write_lang(path: &Path, lang: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let body = serde_json::json!({ "lang": lang });
    fs::write(path, serde_json::to_string_pretty(&body).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_lang(app: AppHandle) -> Result<String, String> {
    Ok(read_lang(&lang_path(&app)?))
}

#[tauri::command]
fn set_lang(app: AppHandle, lang: String) -> Result<(), String> {
    write_lang(&lang_path(&app)?, &lang)
}

fn field(content: &str, key: &str) -> Option<String> {
    content
        .lines()
        .find_map(|l| l.strip_prefix(&format!("{key}:")))
        .map(|v| v.trim().to_string())
}

#[tauri::command]
fn list_roles(app: AppHandle) -> Result<Vec<Role>, String> {
    let dir = data_dir(&app)?.join("roles");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for (name, content) in DEFAULT_ROLES {
        let p = dir.join(name);
        if !p.exists() {
            fs::write(&p, content).map_err(|e| e.to_string())?;
        }
    }
    let mut roles = Vec::new();
    for entry in fs::read_dir(&dir).map_err(|e| e.to_string())? {
        let p = entry.map_err(|e| e.to_string())?.path();
        if p.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        let content = fs::read_to_string(&p).map_err(|e| e.to_string())?;
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("rol").to_string();
        roles.push(Role {
            file: stem.clone(),
            id: field(&content, "id").unwrap_or(stem.clone()),
            name: field(&content, "nombre").unwrap_or(stem),
            content,
        });
    }
    roles.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(roles)
}

fn safe_name(s: &str) -> Result<String, String> {
    let n: String = s
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    if n.is_empty() {
        Err(err(INVALID_ROLE_NAME, "Nombre de rol inválido"))
    } else {
        Ok(n)
    }
}

fn write_role(app: &AppHandle, file: &str, content: &str) -> Result<String, String> {
    let name = safe_name(file)?;
    let dir = data_dir(app)?.join("roles");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    fs::write(dir.join(format!("{name}.md")), content).map_err(|e| e.to_string())?;
    Ok(name)
}

#[tauri::command]
fn save_role(app: AppHandle, file: String, content: String) -> Result<String, String> {
    write_role(&app, &file, &content)
}

/// Importa un skill de rol (.md) desde cualquier carpeta.
#[tauri::command]
fn import_role(app: AppHandle, path: String) -> Result<String, String> {
    let content = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let stem = PathBuf::from(&path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("rol")
        .to_string();
    write_role(&app, &stem, &content)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .manage(asr::TranscribeState::default())
        .invoke_handler(tauri::generate_handler![
            start_recording,
            stop_recording,
            list_input_devices,
            get_lang,
            set_lang,
            history::list_recordings,
            history::search_recordings,
            history::delete_recording,
            list_roles,
            save_role,
            import_role,
            llm::get_settings,
            llm::save_settings,
            llm::save_token,
            llm::has_token,
            llm::delete_token,
            llm::generate_minutes,
            export::export_minutes,
            asr::list_models,
            asr::download_model,
            asr::prepare_audio,
            asr::transcribe,
            asr::transcribe_api,
            asr::cancel_transcription
        ])
        .run(tauri::generate_context!())
        .expect("error al iniciar MinutasAI");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_idioma_se_guarda_y_se_lee() {
        let dir = std::env::temp_dir().join("minutasai-lang-test");
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("lang.json");

        // Sin archivo todavía no hay preferencia.
        assert_eq!(read_lang(&path), "");

        write_lang(&path, "en").unwrap();
        assert_eq!(read_lang(&path), "en");

        write_lang(&path, "es").unwrap();
        assert_eq!(read_lang(&path), "es");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn un_archivo_corrupto_no_rompe_la_app() {
        let dir = std::env::temp_dir().join("minutasai-lang-test-roto");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("lang.json");
        fs::write(&path, "{ esto no es json").unwrap();
        assert_eq!(read_lang(&path), "");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn el_nombre_del_rol_se_sanitiza() {
        assert_eq!(safe_name("Project Manager").unwrap(), "ProjectManager");
        assert_eq!(safe_name("rol/../archivo").unwrap(), "rolarchivo");
        assert!(safe_name("***").is_err());
    }
}
