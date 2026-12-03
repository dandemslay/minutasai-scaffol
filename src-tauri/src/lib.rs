pub mod asr;
mod audio;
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
use tauri::{AppHandle, Manager, State};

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
) -> Result<String, String> {
    let mut slot = state.recorder.lock().map_err(|e| e.to_string())?;
    if slot.is_some() {
        return Err("Ya hay una grabación en curso".into());
    }
    let dir = data_dir(&app)?.join("recordings");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_secs();
    let path = dir.join(format!("rec-{ts}.wav"));
    *slot = Some(audio::start(path.clone(), app.clone(), with_mic.unwrap_or(false))?);
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
fn stop_recording(app: AppHandle, state: State<AppState>) -> Result<String, String> {
    let rec = state
        .recorder
        .lock()
        .map_err(|e| e.to_string())?
        .take()
        .ok_or("No hay una grabación en curso")?;
    let path = rec.stop()?;
    history::add(&app, Path::new(&path));
    Ok(path)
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
        Err("Nombre de rol inválido".into())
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
            history::list_recordings,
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
