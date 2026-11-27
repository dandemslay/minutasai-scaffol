use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{fs, path::PathBuf, thread, time::Duration};
use tauri::{AppHandle, Emitter};

const SERVICE: &str = "MinutasAI";
const CHUNK_CHARS: usize = 8000;

const MAP_PROMPT: &str = "Eres un asistente que toma notas. Del fragmento de reunión que recibirás, extrae en español y en viñetas: temas tratados, decisiones, acciones (con responsable y fecha si se mencionan), riesgos y preguntas abiertas. Conserva nombres, cifras y fechas exactos. No inventes nada.";

#[derive(Serialize, Deserialize, Default)]
pub struct Settings {
    pub provider: String,
    pub base_url: String,
    pub model: String,
}

#[derive(Serialize, Clone)]
struct Step {
    done: usize,
    total: usize,
}

fn settings_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(crate::data_dir(app)?.join("settings.json"))
}

#[tauri::command]
pub fn get_settings(app: AppHandle) -> Result<Settings, String> {
    let p = settings_path(&app)?;
    if !p.exists() {
        return Ok(Settings::default());
    }
    let s = fs::read_to_string(p).map_err(|e| e.to_string())?;
    serde_json::from_str(&s).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_settings(app: AppHandle, settings: Settings) -> Result<(), String> {
    let p = settings_path(&app)?;
    if let Some(dir) = p.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let s = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    fs::write(p, s).map_err(|e| e.to_string())
}

fn entry(provider: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, provider).map_err(|e| e.to_string())
}

/// Token guardado para un proveedor (lo usan también las transcripciones por API).
pub(crate) fn get_key(provider: &str) -> Option<String> {
    entry(provider).ok().and_then(|e| e.get_password().ok())
}

#[tauri::command]
pub fn save_token(provider: String, token: String) -> Result<(), String> {
    entry(&provider)?.set_password(&token).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn has_token(provider: String) -> bool {
    entry(&provider).ok().and_then(|e| e.get_password().ok()).is_some()
}

#[tauri::command]
pub fn delete_token(provider: String) -> Result<(), String> {
    match entry(&provider)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

fn split_chunks(text: &str, max: usize) -> Vec<String> {
    let mut chunks = Vec::new();
    let mut cur = String::new();
    for line in text.lines() {
        if !cur.is_empty() && cur.len() + line.len() + 1 > max {
            chunks.push(std::mem::take(&mut cur));
        }
        if line.len() > max {
            let mut piece = String::new();
            for ch in line.chars() {
                if piece.len() + ch.len_utf8() > max {
                    chunks.push(std::mem::take(&mut piece));
                }
                piece.push(ch);
            }
            cur = piece;
        } else {
            if !cur.is_empty() {
                cur.push('\n');
            }
            cur.push_str(line);
        }
    }
    if !cur.is_empty() {
        chunks.push(cur);
    }
    chunks
}

/// Llamada a un endpoint compatible con OpenAI (/chat/completions) con reintentos ante 429 y 5xx.
fn chat(base_url: &str, key: Option<&str>, model: &str, system: &str, user: &str) -> Result<String, String> {
    let url = format!("{}/chat/completions", base_url.trim_end_matches('/'));
    let body = json!({
        "model": model,
        "temperature": 0.2,
        "messages": [
            { "role": "system", "content": system },
            { "role": "user", "content": user }
        ]
    });
    let mut attempt: u64 = 0;
    loop {
        let mut req = ureq::post(&url)
            .timeout(Duration::from_secs(180))
            .set("Content-Type", "application/json");
        if let Some(k) = key {
            req = req.set("Authorization", &format!("Bearer {k}"));
        }
        match req.send_json(body.clone()) {
            Ok(resp) => {
                let v: serde_json::Value = resp.into_json().map_err(|e| e.to_string())?;
                return v["choices"][0]["message"]["content"]
                    .as_str()
                    .map(|s| s.trim().to_string())
                    .ok_or_else(|| "La respuesta del proveedor no trae contenido".to_string());
            }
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

#[tauri::command]
pub async fn generate_minutes(
    app: AppHandle,
    transcript: String,
    role_prompt: String,
    provider: String,
    base_url: String,
    model: String,
) -> Result<String, String> {
    if transcript.trim().is_empty() {
        return Err("No hay texto para resumir".into());
    }
    if base_url.trim().is_empty() || model.trim().is_empty() {
        return Err("Configura proveedor y modelo en Ajustes".into());
    }
    let key = entry(&provider).ok().and_then(|e| e.get_password().ok());
    let is_local = base_url.contains("localhost") || base_url.contains("127.0.0.1");
    if key.is_none() && !is_local {
        return Err("Falta el token de este proveedor. Guárdalo en Ajustes.".into());
    }

    tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        let k = key.as_deref();
        let chunks = split_chunks(&transcript, CHUNK_CHARS);

        if chunks.len() == 1 {
            let _ = app.emit("minutes-progress", Step { done: 0, total: 1 });
            let user = format!("Transcripción de la reunión:\n\n{}", chunks[0]);
            return chat(&base_url, k, &model, &role_prompt, &user);
        }

        let total = chunks.len() + 1;
        let mut partials = Vec::new();
        for (i, c) in chunks.iter().enumerate() {
            let _ = app.emit("minutes-progress", Step { done: i, total });
            let notes = chat(&base_url, k, &model, MAP_PROMPT, c)?;
            partials.push(format!("### Fragmento {}\n{}", i + 1, notes));
        }
        let _ = app.emit("minutes-progress", Step { done: chunks.len(), total });
        let user = format!(
            "Estas son las notas por fragmento de una misma reunión. Genera la minuta final siguiendo tus instrucciones:\n\n{}",
            partials.join("\n\n")
        );
        chat(&base_url, k, &model, &role_prompt, &user)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_chunks_respeta_el_maximo_y_las_lineas() {
        assert_eq!(split_chunks("a\nb\nc", 3), vec!["a\nb".to_string(), "c".to_string()]);
    }

    #[test]
    fn split_chunks_parte_lineas_largas() {
        let chunks = split_chunks("abcdef", 4);
        assert_eq!(chunks, vec!["abcd".to_string(), "ef".to_string()]);
    }
}
