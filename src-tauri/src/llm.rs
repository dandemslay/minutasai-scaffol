use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{fs, path::PathBuf, thread, time::Duration};
use tauri::{AppHandle, Emitter};

use crate::errors::{
    self, EMPTY_TRANSCRIPT, MISSING_PROVIDER_SETTINGS, MISSING_TOKEN, PROVIDER_ERROR,
    PROVIDER_NO_CONTENT,
};

const SERVICE: &str = "MinutasAI";
const CHUNK_CHARS: usize = 8000;

const MAP_PROMPT: &str = "Eres un asistente que toma notas. Del fragmento de reunión que recibirás, extrae en español y en viñetas: temas tratados, decisiones, acciones (con responsable y fecha si se mencionan), riesgos y preguntas abiertas. Conserva nombres, cifras y fechas exactos. No inventes nada.";

/// Idioma en que se redactan las notas por fragmento y la minuta final.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Lang {
    #[default]
    Es,
    En,
}

impl Lang {
    pub fn from_code(code: &str) -> Self {
        match code {
            "en" => Lang::En,
            _ => Lang::Es,
        }
    }

    /// Instrucción que se añade al prompt para que la minuta salga en el
    /// idioma de la interfaz. Gana sobre el idioma que mencione el rol.
    fn instruction(self) -> &'static str {
        match self {
            Lang::Es => "Redacta la minuta en español, aunque las instrucciones del rol digan otro idioma. Usa también los títulos de sección en español.",
            Lang::En => "Write the minutes in English, even if the role instructions mention another language. Use English section headings as well.",
        }
    }

    /// Prompt de notas por fragmento, en el idioma de la interfaz.
    fn map_prompt(self) -> &'static str {
        match self {
            Lang::Es => MAP_PROMPT,
            Lang::En => "You are a note-taking assistant. From the meeting excerpt you receive, extract in English and as bullet points: topics discussed, decisions, actions (with owner and date if mentioned), risks and open questions. Keep names, figures and dates exactly as stated. Do not invent anything.",
        }
    }

    /// Texto que acompaña a los fragmentos al consolidar la minuta final.
    fn consolidation_prompt(self) -> &'static str {
        match self {
            Lang::Es => "Estas son las notas por fragmento de una misma reunión. Genera la minuta final siguiendo tus instrucciones:",
            Lang::En => "These are the notes for each excerpt of the same meeting. Generate the final minutes following your instructions:",
        }
    }

    /// Encabezado de cada fragmento en las notas consolidadas.
    fn fragment_title(self, index: usize) -> String {
        match self {
            Lang::Es => format!("### Fragmento {index}"),
            Lang::En => format!("### Excerpt {index}"),
        }
    }

    /// Texto con la transcripción que se envía al proveedor.
    fn transcript_label(self) -> &'static str {
        match self {
            Lang::Es => "Transcripción de la reunión:",
            Lang::En => "Meeting transcript:",
        }
    }
}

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

pub fn split_chunks(text: &str, max: usize) -> Vec<String> {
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
                    .ok_or_else(|| {
                        errors::err(
                            PROVIDER_NO_CONTENT,
                            "La respuesta del proveedor no trae contenido",
                        )
                    });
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
                // El detalle solo lleva el código HTTP y la respuesta cruda:
                // la interfaz lo envuelve con el mensaje de su idioma.
                return Err(errors::err(
                    PROVIDER_ERROR,
                    format!("{code}: {detail}"),
                ));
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
    lang: Option<String>,
) -> Result<String, String> {
    let lang = Lang::from_code(lang.as_deref().unwrap_or("es"));
    if transcript.trim().is_empty() {
        return Err(errors::err(EMPTY_TRANSCRIPT, "No hay texto para resumir"));
    }
    if base_url.trim().is_empty() || model.trim().is_empty() {
        return Err(errors::err(
            MISSING_PROVIDER_SETTINGS,
            "Configura proveedor y modelo en Ajustes",
        ));
    }
    let key = entry(&provider).ok().and_then(|e| e.get_password().ok());
    let is_local = base_url.contains("localhost") || base_url.contains("127.0.0.1");
    if key.is_none() && !is_local {
        return Err(errors::err(
            MISSING_TOKEN,
            "Falta el token de este proveedor. Guárdalo en Ajustes.",
        ));
    }

    tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        let k = key.as_deref();
        let chunks = split_chunks(&transcript, CHUNK_CHARS);
        // El prompt del rol define el formato; el idioma lo fija la interfaz.
        let system = format!("{}\n\n{}", role_prompt.trim(), lang.instruction());

        if chunks.len() == 1 {
            let _ = app.emit("minutes-progress", Step { done: 0, total: 1 });
            let user = format!("{}\n\n{}", lang.transcript_label(), chunks[0]);
            return chat(&base_url, k, &model, &system, &user);
        }

        let total = chunks.len() + 1;
        let mut partials = Vec::new();
        for (i, c) in chunks.iter().enumerate() {
            let _ = app.emit("minutes-progress", Step { done: i, total });
            let notes = chat(&base_url, k, &model, lang.map_prompt(), c)?;
            partials.push(format!("{}\n{}", lang.fragment_title(i + 1), notes));
        }
        let _ = app.emit("minutes-progress", Step { done: chunks.len(), total });
        let user = format!(
            "{}\n\n{}",
            lang.consolidation_prompt(),
            partials.join("\n\n")
        );
        chat(&base_url, k, &model, &system, &user)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_idioma_se_toma_del_codigo() {
        assert_eq!(Lang::from_code("en"), Lang::En);
        assert_eq!(Lang::from_code("es"), Lang::Es);
        // Cualquier valor desconocido cae en español.
        assert_eq!(Lang::from_code("fr"), Lang::Es);
        assert_eq!(Lang::from_code(""), Lang::Es);
    }

    #[test]
    fn cada_idioma_tiene_su_instruccion() {
        assert!(Lang::Es.instruction().contains("español"));
        assert!(Lang::En.instruction().contains("English"));
        assert!(Lang::Es.map_prompt().contains("español"));
        assert!(Lang::En.map_prompt().contains("English"));
        assert!(Lang::Es.transcript_label().contains("Transcripción"));
        assert!(Lang::En.transcript_label().contains("transcript"));
    }

    #[test]
    fn el_titulo_de_fragmento_lleva_el_numero() {
        assert_eq!(Lang::Es.fragment_title(2), "### Fragmento 2");
        assert_eq!(Lang::En.fragment_title(2), "### Excerpt 2");
    }
}
