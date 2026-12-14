//! Errores con código estable.
//!
//! Formato: `<codigo>: <detalle>`. La interfaz traduce el código al idioma
//! activo y, si no lo reconoce, muestra el detalle tal cual.
//!
//! ```ignore
//! return Err(errors::err("no_output_device", "No hay dispositivo de salida"));
//! ```

/// Envuelve un detalle en un error con código.
pub fn err(code: &str, detail: impl std::fmt::Display) -> String {
    format!("{code}: {detail}")
}

// Códigos de audio.
pub const NO_OUTPUT_DEVICE: &str = "no_output_device";
pub const NO_INPUT_DEVICE: &str = "no_input_device";
pub const MIC_DEVICE_NOT_FOUND: &str = "mic_device_not_found";
pub const MIC_OPEN_FAILED: &str = "mic_open_failed";
pub const UNSUPPORTED_FORMAT: &str = "unsupported_format";
pub const UNSUPPORTED_MIC_FORMAT: &str = "unsupported_mic_format";
pub const AUDIO_THREAD_FAILED: &str = "audio_thread_failed";

// Códigos de transcripción.
pub const INVALID_AUDIO_FORMAT: &str = "invalid_audio_format";
pub const MODEL_NOT_DOWNLOADED: &str = "model_not_downloaded";
pub const TRANSCRIPTION_CANCELLED: &str = "transcription_cancelled";
pub const EMPTY_AUDIO: &str = "empty_audio";
pub const FFMPEG_FAILED: &str = "ffmpeg_failed";

// Códigos del proveedor de IA.
pub const EMPTY_TRANSCRIPT: &str = "empty_transcript";
pub const MISSING_PROVIDER_SETTINGS: &str = "missing_provider_settings";
pub const MISSING_TOKEN: &str = "missing_token";
pub const PROVIDER_NO_CONTENT: &str = "provider_no_content";
pub const PROVIDER_ERROR: &str = "provider_error";

// Códigos de exportación y roles.
pub const FONT_NOT_FOUND: &str = "font_not_found";
pub const INVALID_ROLE_NAME: &str = "invalid_role_name";
pub const ALREADY_RECORDING: &str = "already_recording";
pub const NO_RECORDING: &str = "no_recording";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_error_lleva_codigo_y_detalle() {
        let e = err(NO_OUTPUT_DEVICE, "sin dispositivo");
        assert!(e.starts_with("no_output_device: "));
        assert!(e.ends_with("sin dispositivo"));
    }

    #[test]
    fn el_detalle_puede_contener_dos_puntos() {
        let e = err(PROVIDER_ERROR, "429: límite de tasa");
        // La interfaz separa el código con el primer dos puntos.
        assert_eq!(e.split(':').next(), Some("provider_error"));
    }
}
