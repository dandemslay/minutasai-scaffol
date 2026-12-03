# Prueba de humo: instalador y portable

GitHub Actions ejecuta `npm run smoke` para servir el build del frontend y verificar que responda con el HTML y el bundle JavaScript esperados. Esta comprobación no reemplaza la validación manual del instalador, el audio ni la transcripción descrita abajo.

Hazla en una máquina virtual limpia de Windows 10 y otra de Windows 11, sin Rust, Node ni ffmpeg instalados.

## Instalador (NSIS)
1. Ejecuta el instalador `MinutasAI_x.y.z_x64-setup.exe`. Se instala para el usuario actual, sin permisos de administrador.
2. Abre la app. Debe cargar la interfaz (WebView2 viaja incluido como bootstrapper).
3. Reproduce un video o música y pulsa Iniciar grabación. Espera 10 segundos y detén. Debe aparecer un `.wav` con sonido.
4. Repite el paso 3 marcando "Incluir el micrófono". El `.wav` debe traer la voz del micro mezclada con el audio del sistema.
5. En la pestaña Grabar, usa la caja de búsqueda del historial con una palabra que aparezca en una transcripción. Debe filtrar y mostrar el fragmento del texto.
6. En Transcribir, elige ese archivo, motor Whisper local, modelo `tiny` e idioma Español. El modelo se descarga y se muestran segmentos.
7. Importa un `.mp4` o `.mp3` y repite. Confirma que ffmpeg convierte sin errores.
8. En Ajustes, configura un proveedor (o Ollama local), guarda el token y genera una minuta con el rol PM.
9. Exporta a `.md`, `.docx` y `.pdf`; abre el `.docx` en Word y el `.pdf` en un visor. Comprueba que el PDF trae título, secciones y viñetas.
10. Cambia el idioma de la barra lateral a English. Toda la interfaz, incluidos los errores, debe cambiar a inglés. Vuelve a Español.
11. Desinstala desde Configuración de Windows y verifica que no queda el programa.

## Portable (zip)
1. Descomprime `MinutasAI-portable.zip` en una carpeta cualquiera, por ejemplo el escritorio.
2. Ejecuta `minutasai.exe`. Verifica que junto al .exe aparece la carpeta `data/` al grabar.
3. Repite los pasos 3 a 10 del instalador. Grabaciones, modelos, transcripciones y roles deben quedar dentro de `data/`.
4. Mueve la carpeta a otro lugar y confirma que sigue funcionando. Recuerda pegar de nuevo el token de la IA, porque vive en el almacén del sistema.

## Criterios de aceptación
- No aparece ninguna ventana de error de DLL o WebView2 faltante.
- ffmpeg se encuentra sin estar en el PATH.
- Una grabación de 1 minuto se transcribe con el modelo `tiny` en menos de 2 minutos.
- La minuta se genera y se exporta a .docx y .pdf sin errores.
- El micrófono se escucha mezclado con el audio del sistema en el WAV resultante.
- La búsqueda del historial encuentra la palabra dentro de la transcripción.
- La interfaz está disponible en español e inglés, sin textos en el idioma equivocado.

## Firma de código (opcional)
Sin firma, SmartScreen mostrará una advertencia de "editor desconocido". Para evitarla hay que firmar el `.exe` y los instaladores con un certificado de firma de código y configurarlo en `bundle.windows` de `tauri.conf.json`.
