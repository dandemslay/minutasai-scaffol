/**
 * Traducciones de la interfaz (español e inglés).
 *
 * La tabla `es` es la fuente de verdad: `en` debe tener exactamente las
 * mismas claves. Los errores que vienen de Rust llegan con el formato
 * `codigo: detalle`; si el código no se reconoce se muestra el detalle.
 */

export type Lang = "es" | "en";

export const LANGS: Lang[] = ["es", "en"];

export const LANG_LABEL: Record<Lang, string> = {
  es: "Español",
  en: "English",
};

const es = {
  "app.title": "MinutasAI",
  "app.steps": "Etapas",
  "app.settings": "Ajustes",
  "app.settings.hint": "Proveedor y tokens",
  "app.language": "Idioma",

  "tab.record": "Grabar",
  "tab.record.hint": "Audio del sistema",
  "tab.transcribe": "Transcribir",
  "tab.transcribe.hint": "Whisper local o API",
  "tab.minutes": "Minuta",
  "tab.minutes.hint": "Según el rol",

  "record.title": "Grabar el audio del computador",
  "record.description":
    "Captura lo que suena por los parlantes. Avisa a los participantes que la reunión se está grabando.",
  "record.consent":
    "Grabación en curso: avisa a todos los participantes y pide su consentimiento antes de continuar.",
  "record.consentMic": " Se está capturando también el micrófono.",
  "record.meter": "Nivel de audio",
  "record.start": "Iniciar grabación",
  "record.stop": "Detener grabación",
  "record.withMic": "Incluir el micrófono (se mezcla con el audio del sistema)",
  "record.micDevice": "Micrófono",
  "record.micDefault": "Micrófono por defecto",
  "record.micAll": "Todos los dispositivos (mezcla)",
  "record.micNone": "No se detectaron micrófonos",
  "record.micNoneHint": "¿En una VM o escritorio remoto (RDP/Citrix/VDI)? Activa la regrabación de micrófono en el cliente y, si usas Bluetooth, conecta el auricular en modo Manos libres; revisa en Sonido que aparezca como dispositivo de entrada.",
  "record.deviceChanged": "Cambiaste de dispositivo de salida: la grabación sigue con {device}.",
  "record.file": "Archivo: {path}",
  "record.history": "Grabaciones anteriores",
  "record.searchPlaceholder": "Buscar en el historial",
  "record.searchEmpty": "No hay coincidencias",
  "record.searchResults": "{n} coincidencias",
  "record.searchResultsOne": "1 coincidencia",
  "record.transcribe": "Transcribir",
  "record.delete": "Borrar",

  "demo.banner":
    "Versión web: la grabación y la transcripción (Whisper local) funcionan de verdad en tu navegador; ningún archivo sale de tu equipo.",
  "demo.bannerSimulated":
    "Demo web: la grabación y la transcripción están simuladas; ningún archivo sale de tu navegador.",
  "demo.manual": "Manual",
  "demo.download": "Descargar la app",

  "transcribe.title": "Transcribir",
  "transcribe.description":
    "Usa tu última grabación o elige un audio o video. Todo se procesa en tu equipo.",
  "transcribe.choose": "Elegir archivo",
  "transcribe.noFile": "Ningún archivo seleccionado",
  "transcribe.filter": "Audio y video",
  "transcribe.engine": "Motor",
  "transcribe.engineLocal": "Whisper local (privado, sin token)",
  "transcribe.engineCloud": "{name} (nube)",
  "transcribe.enginePaid": "{name} (nube, de pago)",
  "transcribe.engineNote":
    "El audio se envía al proveedor elegido y usa el token guardado en Ajustes para ese proveedor.",
  "transcribe.model": "Modelo",
  "transcribe.modelDownload": "{label} (se descarga)",
  "transcribe.language": "Idioma",
  "transcribe.languageAuto": "Detectar",
  "transcribe.run": "Transcribir",
  "transcribe.cancel": "Cancelar",
  "transcribe.cancelling": "Cancelando…",
  "transcribe.statusDownload": "Descargando el modelo (solo la primera vez)",
  "transcribe.statusPrepare": "Preparando el audio con ffmpeg",
  "transcribe.statusLocal":
    "Transcribiendo. Puede tardar según el modelo y tu procesador",
  "transcribe.statusCloud": "Enviando el audio al proveedor",
  "transcribe.saved": "Guardado en: {txt} y {srt}",

  "settings.title": "Ajustes del proveedor de IA",
  "settings.description":
    "Cualquier servicio compatible con la API de OpenAI. Los nombres de modelo de los planes gratuitos cambian con frecuencia: ajústalos si el proveedor responde que no existen.",
  "settings.provider": "Proveedor",
  "settings.baseUrl": "URL base",
  "settings.model": "Modelo",
  "settings.token": "Token o API key",
  "settings.tokenStored": "Token guardado (escribe para reemplazarlo)",
  "settings.tokenPlaceholder": "Pega tu token",
  "settings.save": "Guardar",
  "settings.deleteToken": "Eliminar token",
  "settings.tokenNote":
    "El token se guarda en el almacén de credenciales del sistema, no en la carpeta de la app.",
  "settings.tokenNoteWeb":
    "El token se guarda solo en este navegador y se envía únicamente al proveedor elegido. Se borra al limpiar los datos del sitio.",
  "settings.saved": "Ajustes guardados",
  "settings.tokenDeleted": "Token eliminado",
  "settings.providerCustom": "Personalizado",

  "minutes.title": "Minuta según el rol",
  "minutes.role": "Rol",
  "minutes.roleInstructions": "Instrucciones del rol (editables)",
  "minutes.saveRole": "Guardar rol",
  "minutes.importRole": "Importar skill (.md)",
  "minutes.roleFilter": "Skill de rol",
  "minutes.newRoleName": "Nombre de un rol nuevo",
  "minutes.createRole": "Crear rol",
  "minutes.roleSaved": "Rol guardado",
  "minutes.transcript": "Transcripción (puedes pegar o editar el texto)",
  "minutes.generate": "Generar minuta",
  "minutes.progressChunk": "Resumiendo fragmento {n} de {total}…",
  "minutes.progressMerge": "Consolidando la minuta final…",
  "minutes.progressStart": "Generando la minuta…",
  "minutes.needsProvider": "Configura un proveedor en Ajustes.",
  "minutes.result": "Minuta (editable)",
  "minutes.copy": "Copiar",
  "minutes.copied": "Copiado al portapapeles",
  "minutes.saveMd": "Guardar .md",
  "minutes.saveDocx": "Guardar .docx",
  "minutes.savePdf": "Guardar .pdf",
  "minutes.print": "Imprimir o guardar PDF",
  "minutes.savedAt": "Guardado en {path}",

  "error.noOutputDevice": "No hay dispositivo de salida de audio",
  "error.noInputDevice": "No hay dispositivo de entrada de audio (micrófono)",
  "error.micDeviceNotFound": "El micrófono seleccionado no está disponible",
  "error.micOpenFailed": "No se pudo abrir el micrófono",
  "error.unsupportedFormat": "Formato de muestra no soportado",
  "error.unsupportedMicFormat": "Formato de muestra del micrófono no soportado",
  "error.audioThreadFailed": "El hilo de audio falló",
  "error.invalidAudioFormat":
    "El audio debe ser WAV 16 kHz mono. Usa prepare_audio primero.",
  "error.modelNotDownloaded": "El modelo no está descargado",
  "error.transcriptionCancelled": "Transcripción cancelada",
  "error.emptyAudio": "El audio está vacío",
  "error.ffmpegFailed": "ffmpeg falló",
  "error.emptyTranscript": "No hay texto para resumir",
  "error.missingProviderSettings": "Configura proveedor y modelo en Ajustes",
  "error.missingToken": "Falta el token de este proveedor. Guárdalo en Ajustes.",
  "error.providerNoContent": "La respuesta del proveedor no trae contenido",
  "error.providerError": "El proveedor respondió con un error",
  "error.fontNotFound":
    "No se encontró una fuente (Segoe UI o Arial) en C:\\Windows\\Fonts",
  "error.invalidRoleName": "Nombre de rol inválido",
  "error.alreadyRecording": "Ya hay una grabación en curso",
  "error.noRecording": "No hay una grabación en curso",
  "error.shareSystemAudio":
    "Debes marcar «Compartir el audio del sistema» al compartir la pantalla para grabar",
  "error.systemAudioLost": "Se dejó de compartir el audio del sistema",
  "error.micLost": "El micrófono se desconectó",
  "error.demoOnlyExport":
    "En la demo web solo se puede exportar Markdown; la app de escritorio exporta DOCX y PDF",
} as const;

export type MsgKey = keyof typeof es;

const en: Record<MsgKey, string> = {
  "app.title": "MinutasAI",
  "app.steps": "Steps",
  "app.settings": "Settings",
  "app.settings.hint": "Provider and tokens",
  "app.language": "Language",

  "tab.record": "Record",
  "tab.record.hint": "System audio",
  "tab.transcribe": "Transcribe",
  "tab.transcribe.hint": "Local Whisper or API",
  "tab.minutes": "Minutes",
  "tab.minutes.hint": "By role",

  "record.title": "Record the computer audio",
  "record.description":
    "Captures what plays through the speakers. Let participants know the meeting is being recorded.",
  "record.consent":
    "Recording in progress: tell all participants and get their consent before continuing.",
  "record.consentMic": " The microphone is being captured as well.",
  "record.meter": "Audio level",
  "record.start": "Start recording",
  "record.stop": "Stop recording",
  "record.withMic": "Include the microphone (mixed with the system audio)",
  "record.micDevice": "Microphone",
  "record.micDefault": "Default microphone",
  "record.micAll": "All devices (mix)",
  "record.micNone": "No microphones detected",
  "record.micNoneHint": "On a VM or remote desktop (RDP/Citrix/VDI)? Enable microphone recording on the client and, if you use Bluetooth, connect the headset in Hands-free mode; check Sound settings to confirm it appears as an input device.",
  "record.deviceChanged": "You changed the output device: recording continues with {device}.",
  "record.file": "File: {path}",
  "record.history": "Previous recordings",
  "record.searchPlaceholder": "Search the history",
  "record.searchEmpty": "No matches",
  "record.searchResults": "{n} matches",
  "record.searchResultsOne": "1 match",
  "record.transcribe": "Transcribe",
  "record.delete": "Delete",

  "demo.banner":
    "Web version: recording and transcription (local Whisper) really run in your browser; no file leaves your machine.",
  "demo.bannerSimulated":
    "Web demo: recording and transcription are simulated; no file leaves your browser.",
  "demo.manual": "Manual",
  "demo.download": "Download the app",

  "transcribe.title": "Transcribe",
  "transcribe.description":
    "Use your latest recording or pick an audio or video file. Everything runs on your computer.",
  "transcribe.choose": "Choose file",
  "transcribe.noFile": "No file selected",
  "transcribe.filter": "Audio and video",
  "transcribe.engine": "Engine",
  "transcribe.engineLocal": "Local Whisper (private, no token)",
  "transcribe.engineCloud": "{name} (cloud)",
  "transcribe.enginePaid": "{name} (cloud, paid)",
  "transcribe.engineNote":
    "The audio is sent to the selected provider and uses the token saved in Settings for that provider.",
  "transcribe.model": "Model",
  "transcribe.modelDownload": "{label} (downloads)",
  "transcribe.language": "Language",
  "transcribe.languageAuto": "Detect",
  "transcribe.run": "Transcribe",
  "transcribe.cancel": "Cancel",
  "transcribe.cancelling": "Cancelling…",
  "transcribe.statusDownload": "Downloading the model (only the first time)",
  "transcribe.statusPrepare": "Preparing the audio with ffmpeg",
  "transcribe.statusLocal":
    "Transcribing. It may take a while depending on the model and your processor",
  "transcribe.statusCloud": "Sending the audio to the provider",
  "transcribe.saved": "Saved in: {txt} and {srt}",

  "settings.title": "AI provider settings",
  "settings.description":
    "Any service compatible with the OpenAI API. Free plan model names change often: adjust them if the provider says they do not exist.",
  "settings.provider": "Provider",
  "settings.baseUrl": "Base URL",
  "settings.model": "Model",
  "settings.token": "Token or API key",
  "settings.tokenStored": "Token saved (type to replace it)",
  "settings.tokenPlaceholder": "Paste your token",
  "settings.save": "Save",
  "settings.deleteToken": "Delete token",
  "settings.tokenNote":
    "The token is stored in the system credential store, not in the app folder.",
  "settings.tokenNoteWeb":
    "The token is stored only in this browser and is sent only to the chosen provider. Clearing the site data deletes it.",
  "settings.saved": "Settings saved",
  "settings.tokenDeleted": "Token deleted",
  "settings.providerCustom": "Custom",

  "minutes.title": "Minutes by role",
  "minutes.role": "Role",
  "minutes.roleInstructions": "Role instructions (editable)",
  "minutes.saveRole": "Save role",
  "minutes.importRole": "Import skill (.md)",
  "minutes.roleFilter": "Role skill",
  "minutes.newRoleName": "Name of a new role",
  "minutes.createRole": "Create role",
  "minutes.roleSaved": "Role saved",
  "minutes.transcript": "Transcript (you can paste or edit the text)",
  "minutes.generate": "Generate minutes",
  "minutes.progressChunk": "Summarizing chunk {n} of {total}…",
  "minutes.progressMerge": "Consolidating the final minutes…",
  "minutes.progressStart": "Generating the minutes…",
  "minutes.needsProvider": "Set up a provider in Settings.",
  "minutes.result": "Minutes (editable)",
  "minutes.copy": "Copy",
  "minutes.copied": "Copied to the clipboard",
  "minutes.saveMd": "Save .md",
  "minutes.saveDocx": "Save .docx",
  "minutes.savePdf": "Save .pdf",
  "minutes.print": "Print or save as PDF",
  "minutes.savedAt": "Saved in {path}",

  "error.noOutputDevice": "No audio output device available",
  "error.noInputDevice": "No audio input device available (microphone)",
  "error.micDeviceNotFound": "The selected microphone is not available",
  "error.micOpenFailed": "Could not open the microphone",
  "error.unsupportedFormat": "Unsupported sample format",
  "error.unsupportedMicFormat": "Unsupported microphone sample format",
  "error.audioThreadFailed": "The audio thread failed",
  "error.invalidAudioFormat":
    "The audio must be 16 kHz mono WAV. Run prepare_audio first.",
  "error.modelNotDownloaded": "The model is not downloaded",
  "error.transcriptionCancelled": "Transcription cancelled",
  "error.emptyAudio": "The audio is empty",
  "error.ffmpegFailed": "ffmpeg failed",
  "error.emptyTranscript": "There is no text to summarise",
  "error.missingProviderSettings": "Set the provider and model in Settings",
  "error.missingToken": "Missing the token for this provider. Save it in Settings.",
  "error.providerNoContent": "The provider response has no content",
  "error.providerError": "The provider returned an error",
  "error.fontNotFound":
    "No font found (Segoe UI or Arial) in C:\\Windows\\Fonts",
  "error.invalidRoleName": "Invalid role name",
  "error.alreadyRecording": "A recording is already in progress",
  "error.noRecording": "There is no recording in progress",
  "error.shareSystemAudio":
    "Check “Share system audio” when sharing your screen to record the meeting",
  "error.systemAudioLost": "System audio sharing stopped",
  "error.micLost": "The microphone disconnected",
  "error.demoOnlyExport":
    "The web demo can only export Markdown; the desktop app exports DOCX and PDF",
};

/** Código de error de Rust → clave de traducción. */
const ERROR_CODES: Record<string, MsgKey> = {
  no_output_device: "error.noOutputDevice",
  no_input_device: "error.noInputDevice",
  mic_device_not_found: "error.micDeviceNotFound",
  mic_open_failed: "error.micOpenFailed",
  share_system_audio: "error.shareSystemAudio",
  system_audio_lost: "error.systemAudioLost",
  mic_lost: "error.micLost",
  unsupported_format: "error.unsupportedFormat",
  unsupported_mic_format: "error.unsupportedMicFormat",
  audio_thread_failed: "error.audioThreadFailed",
  invalid_audio_format: "error.invalidAudioFormat",
  model_not_downloaded: "error.modelNotDownloaded",
  transcription_cancelled: "error.transcriptionCancelled",
  empty_audio: "error.emptyAudio",
  ffmpeg_failed: "error.ffmpegFailed",
  empty_transcript: "error.emptyTranscript",
  missing_provider_settings: "error.missingProviderSettings",
  missing_token: "error.missingToken",
  provider_no_content: "error.providerNoContent",
  provider_error: "error.providerError",
  font_not_found: "error.fontNotFound",
  invalid_role_name: "error.invalidRoleName",
  already_recording: "error.alreadyRecording",
  no_recording: "error.noRecording",
  demo_only_export: "error.demoOnlyExport",
};

const TABLE: Record<Lang, Record<MsgKey, string>> = { es, en };

/** Reemplaza `{clave}` con el valor indicado. */
function interpolate(text: string, vars?: Record<string, string | number>): string {
  if (!vars) return text;
  return text.replace(/\{(\w+)\}/g, (m, k: string) =>
    k in vars ? String(vars[k]) : m,
  );
}

export function t(
  lang: Lang,
  key: MsgKey,
  vars?: Record<string, string | number>,
): string {
  const text = TABLE[lang][key] ?? TABLE.es[key] ?? key;
  return interpolate(text, vars);
}

/**
 * Traduce un error de Rust. Los errores llegan como `codigo: detalle`;
 * si el código se reconoce se usa el mensaje del idioma activo (con el
 * detalle detrás cuando aporta información), si no se devuelve el texto.
 */
export function tError(lang: Lang, raw: string): string {
  const idx = raw.indexOf(":");
  if (idx > 0) {
    const code = raw.slice(0, idx);
    const detail = raw.slice(idx + 1).trim();
    const key = ERROR_CODES[code];
    if (key) {
      const msg = t(lang, key);
      // El detalle de Rust solo se conserva cuando aporta información.
      return detail && needsDetail(key) ? `${msg}: ${detail}` : msg;
    }
  }
  return raw;
}

/** Códigos cuyo detalle de Rust aporta información que sí se muestra. */
function needsDetail(key: MsgKey): boolean {
  return (
    key === "error.providerError" ||
    key === "error.ffmpegFailed" ||
    key === "error.unsupportedFormat" ||
    key === "error.unsupportedMicFormat" ||
    // El detalle es el nombre del micrófono que faltaba.
    key === "error.micDeviceNotFound" ||
    // El detalle lista los endpoints que ve Windows (entradas/salidas):
    // indispensable para saber si es una VM sin micrófono regrabado.
    key === "error.noInputDevice"
  );
}
