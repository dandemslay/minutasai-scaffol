# MinutasAI

App de escritorio (Tauri 2 + React) que graba el audio del sistema, lo transcribe con Whisper y genera minutas según el rol. Hay también una **versión web (PWA)** que hace lo mismo dentro del navegador.

## Estado actual
- Fases 1 a 3 (a validar en Windows): grabar el audio de los parlantes (con opción de mezclar el micrófono), importar audio o video, convertir con ffmpeg, transcribir con Whisper local y generar la minuta según el rol con un LLM compatible con OpenAI. Roles editables, exportación a .md, .docx y .pdf directo, y modo portable.
- Historial de grabaciones en SQLite, con búsqueda por texto dentro de las transcripciones.
- Interfaz en español e inglés, con selector de idioma en la barra lateral.
- También transcribe con Whisper en la nube (Groq, Hugging Face, OpenAI) usando los tokens de Ajustes. El audio sale del equipo en ese modo.
- **Versión web (PWA)** en <https://dandemslay.github.io/minutasai-scaffol/>: graba el audio del sistema y el micrófono desde el navegador, transcribe con Whisper en WebAssembly/WebGPU (o con la API que elijas), exporta .md/.pdf/.docx en el cliente y se instala para usarse sin conexión.
- **Guía de usuario**: [docs/GUIA-DE-USUARIO.md](docs/GUIA-DE-USUARIO.md) (español) · [docs/USER-GUIDE.md](docs/USER-GUIDE.md) (English).
- Pendiente: macOS y Linux, GPU, separación por hablante y ejecutar la prueba de humo (ver BACKLOG.md). Diagramas en docs/DIAGRAMAS.md.

## Requisitos (Windows)
- Node 20+, Rust estable, Visual Studio Build Tools (C++), WebView2.
- Para compilar whisper-rs: CMake y LLVM (libclang), ambos en el PATH.

## Primeros pasos
```bash
npm install
./scripts/fetch-ffmpeg.ps1       # descarga ffmpeg como sidecar (obligatorio, también en dev)
# los íconos ya vienen incluidos; para cambiar el logo: npx tauri icon ruta/a/logo.png
npm run tauri dev
```

## Instalador y portable
```powershell
npm run tauri build              # instaladores en src-tauri/target/release/bundle (NSIS y MSI)
./scripts/make-portable.ps1      # zip portable en dist-portable/
```
En modo portable (archivo `portable.flag` junto al .exe) grabaciones, roles y base de datos se guardan en `data/`.

Windows 11 bloquea los instaladores sin firma con el aviso "Windows protected
your PC". Para diagnosticar el bloqueo y para firmarlos con Azure Artifact
Signing, ver [docs/FIRMA-CODIGO.md](docs/FIRMA-CODIGO.md).

## Transcripción local
- Los modelos se descargan en el primer uso desde Hugging Face (whisper.cpp) a `data/models`.
- `small` es un buen punto de partida; en CPU, `large-v3-turbo` puede ser lento.
- La primera compilación de whisper-rs tarda varios minutos.

## Minutas con IA
- En Ajustes eliges proveedor, URL base, modelo y token. Hay presets para Groq, Gemini, OpenRouter, Hugging Face, Ollama y LM Studio; los nombres de modelo de los planes gratuitos cambian, así que verifícalos.
- El token se guarda en el almacén de credenciales de Windows, por lo que no viaja dentro de la carpeta portable.
- Los proveedores locales (Ollama, LM Studio) no necesitan token.
- Si el texto es largo, se resume por fragmentos y luego se consolida con las instrucciones del rol.

## Release con GitHub Actions
- `ci.yml` corre en cada push y pull request: TypeScript, build del frontend, prueba de humo HTTP del bundle, `cargo check` y `cargo test`.
- `release.yml` se dispara al subir un tag `v*` (por ejemplo `git tag v0.1.0 && git push --tags`): compila los instaladores NSIS y MSI, los publica en un release y adjunta `MinutasAI-portable.zip`.
- `pages.yml` publica la versión web (PWA) en GitHub Pages con cada push a `master` (que se mantiene sincronizado con `development`).
- La guía para validar el resultado está en `docs/PRUEBA-DE-HUMO.md`.

## Notas
- En Windows, el loopback solo entrega datos mientras algo está sonando por los parlantes.
- macOS y Linux requieren otra captura (ScreenCaptureKit, monitor de PulseAudio/PipeWire); ver BACKLOG.md.
- Los roles son archivos `.md` con frontmatter `id` y `nombre`. Se copian a `data/roles` en el primer uso y ahí se pueden editar o agregar.
- El micrófono es opcional: marca "Incluir el micrófono" antes de grabar y su señal se mezcla con el audio del sistema, ajustada a la misma frecuencia de muestreo.
- El PDF se genera dentro de la app (sin pasar por el diálogo de impresión), con las fuentes de Windows embebidas.
- El idioma se elige en la barra lateral y se guarda en `data/lang.json`. También cambia el idioma en que el modelo redacta la minuta.
- El historial guarda cada grabación en SQLite y permite buscar por texto dentro de las transcripciones.
