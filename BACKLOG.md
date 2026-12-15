# Backlog MinutasAI

Estimaciones aproximadas para una persona. Marcar con [x] al completar.

## Fase 1 · Grabación (1 a 2 semanas)
- [x] Esqueleto Tauri 2 + React + Vite
- [x] Captura loopback con cpal a WAV (iniciar y detener)
- [ ] Validar en Windows 10 y 11 con distintos dispositivos de salida
- [x] Mezclar micrófono opcional con el audio del sistema
- [x] Medidor de nivel en vivo (evento Rust → UI)
- [x] Aviso de consentimiento visible mientras se graba
- [x] Historial de grabaciones en SQLite (nombre, duración, fecha)
- [x] Manejar cambio de dispositivo de salida durante la grabación
- [x] Selector de micrófono (por defecto, dispositivo concreto o todos en mezcla) y error traducible si no está disponible

## Fase 2 · Transcripción (1 a 2 semanas)
- [x] ffmpeg como sidecar: extraer audio de video o audio y normalizar a WAV 16 kHz mono
- [x] Importar archivo desde la UI con selector de archivos
- [x] Importar arrastrando y soltando
- [x] Whisper local con whisper-rs; descarga de modelos con barra de progreso
- [x] Proveedor Groq para transcripción en la nube (Whisper por API)
- [x] Proveedor Hugging Face con token
- [x] Proveedor OpenAI (de pago) para transcripción
- [x] Tokens en el almacén seguro del sistema (crate keyring), nunca en texto plano
- [x] Guardar transcripción con segmentos y tiempos; exportar .txt y .srt
- [x] Barra de progreso real durante la transcripción
- [x] Cancelar transcripciones largas
- [ ] Aceleración por GPU (features vulkan o cuda de whisper-rs)

## Fase 3 · Minutas por rol (1 a 2 semanas)
- [x] Cliente LLM compatible con OpenAI (URL base, modelo, token)
- [x] Presets: Groq, Gemini, OpenRouter (modelos gratuitos), Ollama / LM Studio local
- [x] Motor de skills: leer, editar, crear e importar roles .md
- [x] Transcripciones largas: dividir en fragmentos, resumir cada uno y consolidar con el prompt del rol
- [x] Vista previa de la minuta con edición manual
- [x] Exportar a Markdown, DOCX y PDF (el PDF se genera con Imprimir y guardar como PDF)
- [x] PDF generado directamente por la app, sin pasar por el diálogo de impresión
- [x] Manejo de límites de tasa y reintentos

## Fase 4 · Empaquetado (1 semana)
- [x] Script de portable para Windows (scripts/make-portable.ps1)
- [x] Incluir ffmpeg.exe en el instalador y en el zip portable
- [x] WebView2: runtime fijo o bootstrapper para Windows 10
- [x] GitHub Actions: CI (tsc, cargo check y test) y release con instaladores y portable (solo Windows por ahora)
- [x] Firma de código del .exe (opcional) — con Azure Artifact Signing; ver docs/FIRMA-CODIGO.md
- [x] Infra de firma: scripts/setup-artifact-signing.ps1, scripts/setup-github-secrets.ps1, scripts/sign.ps1, diagnose-block.ps1 y pasos de firma en release.yml (probado con firmante stub y con certificado autofirmado)
- [ ] Crear la cuenta de Azure Artifact Signing (bloqueado: hace falta suscripción en el tenant y la validación de identidad de Microsoft, 1-30 días hábiles — ver docs/FIRMA-CODIGO.md)
- [x] Versión web (PWA) en GitHub Pages: grabación real del audio del sistema y del micrófono, transcripción local con Whisper en WebAssembly/WebGPU, exportación .md/.pdf/.docx en el cliente, instalable y sin conexión (pages.yml)
- [ ] Versión web: audio del sistema completo en macOS e iOS (el navegador solo entrega el de la pestaña compartida)
- [x] Guía de usuario en español e inglés (docs/GUIA-DE-USUARIO.md y docs/USER-GUIDE.md)
- [ ] Ejecutar la prueba de humo en una VM limpia (guía en docs/PRUEBA-DE-HUMO.md)

## Fase 5 · Extras
- [ ] Separación por hablante (pyannote como sidecar, requiere token de Hugging Face)
- [ ] Captura en macOS (ScreenCaptureKit) y Linux (PipeWire)
- [x] Búsqueda de texto en el historial
- [ ] Resumen en vivo durante la reunión
- [x] Interfaz en inglés y español
