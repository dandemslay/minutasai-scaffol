# MinutasAI · Guía de usuario

Guía completa para usar MinutasAI en Windows: grabar una reunión, transcribirla
y generar la minuta según el rol. Disponible también en
[English](USER-GUIDE.md).

- **Versión web (PWA)**: <https://dandemslay.github.io/minutasai-scaffol/>
- **Descargas**: <https://github.com/dandemslay/minutasai-scaffol/releases>
- **Código**: <https://github.com/dandemslay/minutasai-scaffol>

---

## 1. Qué es MinutasAI

MinutasAI es una app de escritorio para Windows que:

1. **Grab**a el audio de tu computadora (los parlantes) durante una reunión,
   con opción de mezclar el micrófono.
2. **Transcribe** esa grabación (o cualquier audio o video) con Whisper —
   localmente en tu equipo o mediante un proveedor en la nube.
3. **Genera la minuta** de la reunión con un modelo de IA, siguiendo el
   *rol* que elijas (Project Manager, Tech Lead, QA, Ejecutivo o el tuyo).

Todo el procesamiento de audio y la transcripción local ocurren **en tu
equipo**. Solo envía audio fuera de la computadora si eliges un motor en la
nube (Groq, Hugging Face u OpenAI).

La interfaz está en **español e inglés**, con selector en la barra lateral.

## 2. Instalación

### Requisitos

- Windows 10 u 11 (64 bits).
- WebView2 (viene incluido en Windows 11; el instalador lo agrega si falta).

### Instalador (recomendado)

1. Descarga `MinutasAI_0.1.0_x64-setup.exe` (NSIS) o el `.msi` desde la
   [página de releases](https://github.com/dandemslay/minutasai-scaffol/releases).
2. Ejecútalo. La instalación es **para el usuario actual**: no pide permisos
   de administrador ni UAC.
3. Si Windows muestra *"Windows protected your PC"*, es el aviso de
   SmartScreen para programas sin firma. Pulsa **Más información → Ejecutar
   de todas formas**. Para eliminar ese aviso (o si no aparece esa opción),
   ver [§9 Solución de problemas](#9-soluci%C3%B3n-de-problemas).

### Modo portable

1. Descarga `MinutasAI-portable.zip` y extráelo a cualquier carpeta.
2. Ejecuta `MinutasAI.exe`.

En portable, grabaciones, roles, base de datos y modelos se guardan en la
carpeta `data/` junto al `.exe`, así que puedes llevar la app en un USB.
El ZIP extraído **no** trae el Mark of the Web de la descarga, así que
suele abrirse sin el aviso de SmartScreen.

### Verificación rápida

Abre la app y comprueba que:

- La barra lateral muestra los tres pasos (Grabar, Transcribir, Minuta) y
  Ajustes.
- El selector de idioma cambia toda la interfaz.
- En **Ajustes** aparecen los proveedores con sus valores por defecto.

## 3. Panorama de la interfaz

| Zona | Qué hace |
|---|---|
| Barra lateral · pasos 1-3 | Navega entre Grabar, Transcribir y Minuta |
| Barra lateral · Ajustes | Proveedor de IA, URL base, modelo y token |
| Barra lateral · Idioma | Español / English (se guarda para la próxima vez) |
| Área principal | Contenido del paso activo |

El flujo habitual es **Grabar → Transcribir → Minuta**, pero puedes entrar
directo a *Transcribir* para procesar un archivo existente.

## 4. Grabar (paso 1)

1. Marca **Incluir el micrófono** si además quieres tu voz (se mezcla con el
   audio del sistema). Al marcarlo aparece el desplegable **Micrófono**: elige
   *Micrófono por defecto*, cualquier micrófono detectado, o **Todos los
   dispositivos (mezcla)** para grabar con varios a la vez.
2. Pulsa **Iniciar grabación**. El reloj arranca, el indicador de nivel
   muestra el volumen en vivo y aparece el aviso de consentimiento.
3. **Avisa a los participantes** de que la reunión se está grabando y pide su
   consentimiento. El aviso permanece visible mientras graba.
4. Pulsa **Detener grabación**. El archivo queda listado en *Grabaciones
   anteriores* y se ofrece pasar a transcribir.

Detalles:

- **Cambio de dispositivo**: si cambias el parlante o los auriculares durante
  la grabación, la app reabre la captura sobre el nuevo dispositivo y lo
  indica en pantalla; la grabación no se corta.
- **Micrófono no disponible**: si el micrófono elegido no está conectado, lo
  tiene ocupado otra aplicación o no soporta la app, la grabación **no se
  inicia** y se muestra el motivo en tu idioma; desmarca la casilla o elige
  otro dispositivo y vuelve a intentarlo.
- **Historial**: cada grabación aparece con nombre, duración y fecha. Los
  botones **Transcribir** y **Borrar** actúan sobre cada una.
- **Búsqueda**: escribe en *Buscar en el historial* para localizar una
  grabación por nombre o por el texto de su transcripción; se muestra un
  extracto con la coincidencia.
- En Windows, el audio del sistema solo se captura mientras algo está
  sonando por los parlantes.

## 5. Transcribir (paso 2)

1. **Elige un archivo** con el botón, o arrástralo y suéltalo sobre la
   ventana (acepta wav, mp3, m4a, flac, ogg, mp4, mkv, mov y webm). Si vienes
   del paso 1, tu grabación ya está seleccionada.
2. Selecciona el **motor**:

   | Motor | Dónde se procesa | Requisito |
   |---|---|---|
   | Whisper local | Tu equipo (privado) | Ninguno; la primera vez descarga el modelo |
   | Groq (nube) | Servicio de Groq | Token en Ajustes |
   | Hugging Face (nube) | Router de Hugging Face | Token en Ajustes |
   | OpenAI (nube, de pago) | OpenAI | Token en Ajustes |

3. Con Whisper local, elige el **modelo**: `tiny`/`base` van rápido con algo
   menos de precisión, `small` es el punto de partida recomendado y
   `large-v3-turbo` da la mejor calidad (y es el más lento). Los modelos que
   aún no tienes muestran *"(se descarga)"* y se descargan al transcribir,
   con barra de progreso.
4. Elige el **idioma** del audio: Español, English o Detectar.
5. Pulsa **Transcribir**. Verás el progreso real por fragmentos y podrás
   **Cancelar** en cualquier momento.
6. Al terminar aparecen los segmentos con su marca de tiempo y la ruta de
   los archivos `transcripcion….txt` y `transcripcion….srt` guardados en
   `transcripts/`.

Notas:

- En modo nube, el audio se envía al proveedor y se usa el token guardado en
  Ajustes para ese proveedor.
- Transcribir un archivo largo en local puede tardar: depende del modelo y
  de tu procesador.

## 6. Minuta (paso 3)

1. Elige el **rol**. Viene con Project Manager, Tech Lead, QA y Ejecutivo.
   Las *instrucciones del rol* son un texto editable: ahí defines el formato
   de la minuta que quieres.
2. Revisa la **transcripción** (se rellena sola al terminar el paso 2; también
   puedes pegar o editar el texto a mano).
3. Pulsa **Generar minuta**. El progreso indica los fragmentos que se
   resumen y la consolidación final.
4. Edita el resultado directamente en el recuadro.

Acciones sobre la minuta:

| Botón | Qué hace |
|---|---|
| Copiar | La copia al portapapeles |
| Guardar .md | Archivo Markdown |
| Guardar .docx | Archivo de Word |
| Guardar .pdf | PDF generado por la app (sin diálogo de impresión) |
| Imprimir o guardar PDF | Usa el diálogo de impresión de Windows |

### Roles

- **Guardar rol** conserva los cambios de las instrucciones.
- **Crear rol**: escribe un nombre y pulsa el botón; se genera con un
  esquema básico (Resumen, Decisiones, Acciones).
- **Importar skill (.md)**: trae un archivo `.md` con frontmatter `id` y
  `nombre`. Los roles viven en `data/roles/` como archivos `.md` y puedes
  editarlos o agregarlos ahí directamente.
- Si el texto es largo, se resume por fragmentos y luego se consolida con
  las instrucciones del rol.

Requisito: tener un proveedor configurado en **Ajustes** (§7).

## 7. Ajustes

En **Ajustes** defines con qué IA se escribe la minuta:

1. **Proveedor**: hay presets para Groq, Google Gemini, OpenAI, OpenRouter,
   Hugging Face, Ollama (local), LM Studio (local) y Personalizado. Cada
   preset rellena URL base y modelo.
2. **URL base y modelo**: ajústalos si el proveedor indica que el modelo no
   existe — los nombres de los modelos de planes gratuitos cambian con
   frecuencia.
3. **Token o API key**: pégalo y pulsa **Guardar**. El token se guarda en el
   **almacén de credenciales de Windows**, no en la carpeta de la app ni en
   texto plano. Con **Eliminar token** lo borras.
4. Los proveedores **locales** (Ollama, LM Studio) no necesitan token.

## 8. Versión web (PWA)

<https://dandemslay.github.io/minutasai-scaffol/>

Es la misma aplicación compilada para el navegador y publicada en GitHub
Pages. Se puede **instalar** como una app más (icono propio, ventana
independiente) y queda **cacheada para abrirse sin conexión**.

### Grabación real en el navegador

- **Audio del sistema**: al pulsar *Iniciar grabación* el navegador pide
  compartir pantalla y **debes marcar «Compartir el audio del sistema»**;
  si no, la app lo indica. En Windows y Linux captura todo lo que suena en
  el equipo (incluido el audio de una VDI o de una llamada); en macOS e iOS
  solo el de la pestaña elegida.
- **Micrófono**: opcional (casilla *Incluir el micrófono*), mezclado con el
  audio del sistema. Se puede elegir un micrófono concreto o *Todos los
  dispositivos* (mezcla), igual que en la app de escritorio.
- El audio se guarda como WAV de 16 kHz en tu navegador (IndexedDB) y
  aparece en el historial, listo para buscar y transcribir.
- Si algo falla verás el motivo exacto, con el mismo diagnóstico
  `in=…; out=…` que la app de escritorio (para distinguir «la VM no tiene
  micrófono» de «no hay nada»).

### Transcripción local con Whisper

- Los modelos se descargan la primera vez que se usan (decenas o cientos
  de megas según el modelo; *Tiny* es el más pequeño) y quedan en la caché
  del navegador: después **el audio no sale de tu equipo**.
- Se ejecuta con **WebGPU** si el navegador la tiene y con **WebAssembly**
  si no. En una VDI sin GPU acelerada funciona, pero más lento.

### Minutas e IA

- **Markdown, PDF y Word (.docx)** se generan en tu navegador y se
  descargan: no interviene ningún servidor.
- Para la minuta con IA, configura el proveedor en *Ajustes* y pega su
  token: se guarda solo en tu navegador y se envía únicamente a ese
  proveedor. El proveedor debe permitir llamadas desde el navegador
  (CORS); si no lo permite, la app te lo dirá. Alternativa: un proveedor
  local como Ollama o LM Studio.

### Instalarla y usarla sin conexión

1. Abre el enlace en Chrome, Edge o Firefox.
2. Pulsa el icono de instalación de la barra de direcciones (o *Instalar
   aplicación* en el menú).
3. A partir de ese momento se abre en su propia ventana y ya está cacheada:
   puedes abrirla sin red. Los modelos de Whisper se descargan en el primer
   uso, así que si quieres transcribir sin conexión, descárgalos antes de
   perder la red (el botón *Descargar* de la lista de modelos).

### Límites de la versión web

- En **macOS e iOS** el audio del sistema solo se captura de la pestaña
  compartida (limitación del navegador); para grabar la llamada completa
  usa la app de escritorio.
- Necesitas HTTPS para que el navegador permita compartir pantalla y
  micrófono (GitHub Pages lo cumple). Si abres la página por **HTTP** en una
  red local, o usas un navegador sin APIs de audio, verás el aviso de *demo*
  y la grabación queda simulada.
- El almacenamiento lo gestiona el navegador: borrar los datos del sitio
  borra grabaciones, modelos y tokens.

## 9. Solución de problemas

| Síntoma | Causa probable | Solución |
|---|---|---|
| *"Windows protected your PC"* al instalar | SmartScreen sin reputación para el archivo | **Más información → Ejecutar de todas formas**. Ver [docs/FIRMA-CODIGO.md](FIRMA-CODIGO.md) para firmar el instalador y eliminar el aviso |
| El aviso no ofrece "Ejecutar de todas formas" | Smart App Control activo en el equipo | Solo lo resuelven la firma o una política de TI; diagnóstico con `scripts/diagnose-block.ps1` |
| *"This app has been blocked by your system administrator"* | Política de AppLocker/WDAC | Que TI autorice la ruta, o firmar el instalador |
| La app no abre o pantalla en blanco | Falta WebView2 | Ejecuta el instalador completo o instala [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) |
| *"No hay dispositivo de salida de audio"* | Sin parlantes/auriculares conectados | Conecta un dispositivo de salida y reintenta |
| *"No hay dispositivo de entrada de audio"* / *"No se detectaron micrófonos"* | VM/VDI sin micrófono regrabado, o Bluetooth en modo solo A2DP | Ver [En una VM o escritorio remoto](#en-una-vm-o-escritorio-remoto-rdpcitrivdi) |
| La grabación queda en silencio | No estaba sonando nada por los parlantes | Reproduce algo mientras grabas; revisa el dispositivo de salida |
| *"Falta el token de este proveedor"* | Sin token en Ajustes | Guarda el token del proveedor en **Ajustes** |
| *"El proveedor respondió con un error"* / modelo inexistente | El modelo gratuito cambió de nombre | Ajusta **URL base** y **modelo** en Ajustes |
| *"El modelo no está descargado"* | Modelo local sin descargar | Elige un modelo con *"(se descarga)"* y transcribe de nuevo |
| Transcripción muy lenta | Modelo grande en CPU | Usa `small` o un motor en la nube |
| *"ffmpeg falló"* | Falta el sidecar | `./scripts/fetch-ffmpeg.ps1` y reinstala |
| Error al guardar el PDF | Sin fuente Segoe UI/Arial | Windows debería tenerlas; revisa `C:\Windows\Fonts` |
| La versión web no carga | Caché del navegador | Recarga con Ctrl+Shift+R |

Para validar una instalación paso a paso, sigue
[docs/PRUEBA-DE-HUMO.md](PRUEBA-DE-HUMO.md).

### En una VM o escritorio remoto (RDP/Citrix/VDI)

*"No hay dispositivo de entrada de audio (micrófono)"* (o *"No se
detectaron micrófonos"*) con el audio de la reunión sonando significa que
**la VM no ve ningún micrófono**: tu Bluetooth/auricular está en el
cliente y solo llega a la VM si el cliente lo **regraba**.

1. **Activa la regrabación de micrófono en el cliente**:
   - **RDP (mstsc)**: *Mostrar opciones → Recursos locales → Audio remoto →
     Audio remoto para grabar → **Grabar desde esta computadora***.
   - **Azure Virtual Desktop (Windows App)**: configuración de la sesión →
     *Audio → Permitir grabación de audio*.
   - **Citrix Workspace**: *Preferencias → Audio → Permitir regrabación de
     micrófono* (además, la política HDX *Microphone audio redirection*
     debe estar habilitada en el directorio de entrega).
   - **VMware Horizon**: *Configuración de cliente → Audio → Habilitar
     grabación de audio*.
2. **Bluetooth**: el auricular se empareja con el **cliente**, no con la
   VM. Conéctalo en modo **Manos libres (HFP)** —en modo solo A2DP no
   tiene micrófono— y déjalo como **dispositivo de entrada predeterminado
   en el cliente** (RDP regraba el predeterminado).
3. **Comprueba dentro de la VM**: *Ajustes → Sistema → Sonido → Entrada*
   debe aparecer algo como *"Micrófono (Remote Desktop Device
   Redirection)"*. Si está **deshabilitado**, actívalo: solo se listan
   entradas activas.
4. En MinutasAI, marca **Incluir el micrófono**: el desplegable mostrará
   el micrófono regrabado, o **Todos los dispositivos (mezcla)** si hay
   varios.

Mientras tanto **puedes seguir grabando el audio del sistema**
(desmarca el micrófono): en una VDI eso captura el audio remoto de la
reunión —la voz de los demás—, pero no la tuya.

El error incluye un diagnóstico con el formato
`in=<n> [nombres]; out=<n> [nombres]` con todos los endpoints que ve
Windows: si `in=0` y `out>0`, el problema está en la regrabación del
cliente, no en MinutasAI.

## 10. Privacidad y seguridad

- **Local por defecto**: grabación, transcripción con Whisper local y
  archivos quedan en tu equipo.
- **Nube solo si la eliges**: los motores Groq/Hugging Face/OpenAI envían el
  audio al proveedor; queda claro en la interfaz al seleccionarlos.
- **Tokens** en el almacén de credenciales de Windows (nunca en texto plano
  ni en la carpeta portable).
- **Consentimiento**: la app muestra el aviso de grabación de forma
  persistente; la responsabilidad de avisar a los participantes es tuya.
- La **versión web** vive en tu navegador: las grabaciones y los modelos se
  guardan en su almacenamiento (IndexedDB y caché) y un token solo sale
  hacia el proveedor que elijas en Ajustes.

## 11. Dónde guarda los datos

| Contenido | Instalado | Portable |
|---|---|---|
| Grabaciones | `%APPDATA%\com.example.minutasai\recordings` | `data\recordings` |
| Transcripciones (.txt/.srt) | `…\transcripts` | `data\transcripts` |
| Modelos de Whisper | `…\models` | `data\models` |
| Roles (.md) | `…\roles` | `data\roles` |
| Historial (SQLite) | `…\history.db` | `data\history.db` |
| Ajustes del proveedor | `…\settings.json` | `data\settings.json` |
| Idioma | `…\lang.json` | `data\lang.json` |

Los tokens **no** están en estas carpetas: viven en el almacén de
credenciales de Windows.

La **versión web** no usa esas carpetas: grabaciones y transcripciones viven
en IndexedDB del navegador, los modelos de Whisper en su caché y los tokens
en `localStorage`; todo se borra al limpiar los datos del sitio.

## 12. Más información

- [docs/PRUEBA-DE-HUMO.md](PRUEBA-DE-HUMO.md) — manual de validación de una
  instalación.
- [docs/FIRMA-CODIGO.md](FIRMA-CODIGO.md) — firma de código y bloqueos de
  SmartScreen / Smart App Control.
- [docs/DIAGRAMAS.md](DIAGRAMAS.md) — diagramas de arquitectura.
- [BACKLOG.md](../BACKLOG.md) — estado y pendientes del proyecto.
- [README.md](../README.md) — compilar desde el código fuente.
