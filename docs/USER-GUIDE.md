# MinutasAI · User Guide

Complete guide to using MinutasAI on Windows: record a meeting, transcribe
it, and generate role-based minutes. Also available in
[Spanish](GUIA-DE-USUARIO.md).

- **Web version (PWA)**: <https://dandemslay.github.io/minutasai-scaffol/>
- **Downloads**: <https://github.com/dandemslay/minutasai-scaffol/releases>
- **Source code**: <https://github.com/dandemslay/minutasai-scaffol>

---

## 1. What is MinutasAI

MinutasAI is a desktop app for Windows that:

1. **Records** your computer's audio (the speakers) during a meeting, with
   an option to mix in the microphone.
2. **Transcribes** that recording (or any audio or video file) with
   Whisper — locally on your machine or through a cloud provider.
3. **Generates the meeting minutes** with an AI model, following the
   *role* you pick (Project Manager, Tech Lead, QA, Executive, or your own).

All audio processing and local transcription happen **on your computer**.
Audio leaves your machine only if you choose a cloud engine (Groq, Hugging
Face, or OpenAI).

The interface is available in **Spanish and English**, with a language
switcher in the sidebar.

## 2. Installation

### Requirements

- Windows 10 or 11 (64-bit).
- WebView2 (built into Windows 11; the installer adds it if missing).

### Installer (recommended)

1. Download `MinutasAI_0.1.0_x64-setup.exe` (NSIS) or the `.msi` from the
   [releases page](https://github.com/dandemslay/minutasai-scaffol/releases).
2. Run it. The install is **per-user**: no administrator rights or UAC
   prompt.
3. If Windows shows *"Windows protected your PC"*, that is the SmartScreen
   warning for unsigned programs. Click **More info → Run anyway**. To
   remove the warning (or if that option is missing), see
   [§9 Troubleshooting](#9-troubleshooting).

### Portable mode

1. Download `MinutasAI-portable.zip` and extract it anywhere.
2. Run `MinutasAI.exe`.

In portable mode, recordings, roles, database, and models are stored in the
`data/` folder next to the `.exe`, so you can carry the app on a USB stick.
The extracted ZIP files do **not** carry the download's Mark of the Web, so
they usually open without the SmartScreen warning.

### Quick check

Open the app and confirm:

- The sidebar shows the three steps (Record, Transcribe, Minutes) plus
  Settings.
- The language switcher changes the whole interface.
- **Settings** lists the providers with their default values.

## 3. Interface overview

| Area | What it does |
|---|---|
| Sidebar · steps 1-3 | Switch between Record, Transcribe, and Minutes |
| Sidebar · Settings | AI provider, base URL, model, and token |
| Sidebar · Language | Español / English (remembered between sessions) |
| Main area | Content of the active step |

The usual flow is **Record → Transcribe → Minutes**, but you can jump
straight to *Transcribe* to process an existing file.

## 4. Record (step 1)

1. Check **Include the microphone** if you also want your own voice (it is
   mixed with the system audio). A **Microphone** dropdown appears: pick
   *Default microphone*, any detected microphone, or **All devices (mix)**
   to record with several at once.
2. Click **Start recording**. The clock starts, the level meter shows live
   volume, and the consent notice appears.
3. **Tell the participants** the meeting is being recorded and get their
   consent. The notice stays visible while recording.
4. Click **Stop recording**. The file is listed under *Previous
   recordings*, ready to transcribe.

Details:

- **Device change**: if you switch speakers or headphones mid-recording,
  the app reopens the capture on the new device and shows a notice; the
  recording does not stop.
- **Microphone unavailable**: if the chosen microphone is not connected, is
  in use by another application, or is not supported, the recording **does
  not start** and the reason is shown in your language; uncheck the box or
  pick another device and try again.
- **History**: every recording appears with name, duration, and date. The
  **Transcribe** and **Delete** buttons act on each one.
- **Search**: type in *Search the history* to find a recording by name or
  by the text of its transcript; a matching excerpt is shown.
- On Windows, system audio is only captured while something is actually
  playing through the speakers.

## 5. Transcribe (step 2)

1. **Choose a file** with the button, or drag and drop it onto the window
   (wav, mp3, m4a, flac, ogg, mp4, mkv, mov, and webm are accepted). If you
   came from step 1, your recording is already selected.
2. Pick the **engine**:

   | Engine | Where it runs | Requirement |
   |---|---|---|
   | Local Whisper | Your machine (private) | None; the model downloads on first use |
   | Groq (cloud) | Groq's service | Token in Settings |
   | Hugging Face (cloud) | Hugging Face router | Token in Settings |
   | OpenAI (cloud, paid) | OpenAI | Token in Settings |

3. With local Whisper, choose the **model**: `tiny`/`base` are fast with
   slightly less accuracy, `small` is the recommended starting point, and
   `large-v3-turbo` gives the best quality (and is the slowest). Models you
   don't have yet show *"(downloads)"* and are fetched when you transcribe,
   with a progress bar.
4. Choose the audio **language**: Español, English, or Detect.
5. Click **Transcribe**. You will see real per-chunk progress and can
   **Cancel** at any time.
6. When finished, the segments with timestamps appear, plus the paths of
   the `transcription….txt` and `transcription….srt` files saved under
   `transcripts/`.

Notes:

- In cloud mode, the audio is sent to the provider and the token saved in
  Settings for that provider is used.
- Transcribing a long file locally can take a while: it depends on the
  model and your processor.

## 6. Minutes (step 3)

1. Pick the **role**. Project Manager, Tech Lead, QA, and Executive are
   included. The *role instructions* are an editable text: that is where
   you define the format of the minutes you want.
2. Review the **transcript** (it fills in automatically after step 2; you
   can also paste or edit the text by hand).
3. Click **Generate minutes**. The progress shows the chunks being
   summarized and the final consolidation.
4. Edit the result directly in the box.

Actions on the minutes:

| Button | What it does |
|---|---|
| Copy | Copies to the clipboard |
| Save .md | Markdown file |
| Save .docx | Word file |
| Save .pdf | PDF generated by the app (no print dialog) |
| Print or save PDF | Uses the Windows print dialog |

### Roles

- **Save role** keeps the instruction edits.
- **Create role**: type a name and click the button; it is created with a
  basic outline (Summary, Decisions, Actions).
- **Import skill (.md)**: brings in an `.md` file with `id` and `nombre`
  frontmatter. Roles live in `data/roles/` as `.md` files and you can edit
  or add them there directly.
- For long texts, the transcript is summarized in chunks and then
  consolidated with the role instructions.

Requires a provider configured in **Settings** (§7).

## 7. Settings

**Settings** defines which AI writes the minutes:

1. **Provider**: presets exist for Groq, Google Gemini, OpenAI, OpenRouter,
   Hugging Face, Ollama (local), LM Studio (local), and Custom. Each preset
   fills in base URL and model.
2. **Base URL and model**: adjust them if the provider says the model does
   not exist — free-plan model names change often.
3. **Token or API key**: paste it and click **Save**. The token is stored
   in the **Windows credential store**, not in the app folder and never in
   plain text. **Delete token** removes it.
4. **Local** providers (Ollama, LM Studio) need no token.

## 8. Web version (PWA)

<https://dandemslay.github.io/minutasai-scaffol/>

This is the same application compiled for the browser and published on
GitHub Pages. You can **install** it like any other app (its own icon, its
own window) and it stays **cached so it opens offline**.

### Real recording in the browser

- **System audio**: when you press *Start recording* the browser asks to
  share your screen and you **must tick “Share system audio”**, otherwise
  the app tells you so. On Windows and Linux it captures everything the
  machine plays (including the audio of a VDI or a call); on macOS and iOS
  only the audio of the chosen tab.
- **Microphone**: optional (the *Include the microphone* checkbox), mixed
  with the system audio. You can pick a specific microphone or *All
  devices* (mix), just like in the desktop app.
- The audio is saved as a 16 kHz WAV in your browser (IndexedDB) and shows
  up in the history, ready to search and transcribe.
- If something fails you get the exact reason, with the same
  `in=…; out=…` diagnosis as the desktop app (to tell “this VM has no
  microphone” from “there is nothing”).

### Local transcription with Whisper

- The models are downloaded the first time you use them (tens or hundreds
  of megabytes depending on the model; *Tiny* is the smallest) and stay in
  the browser cache: after that **your audio never leaves your machine**.
- They run on **WebGPU** when the browser has it, and on **WebAssembly**
  otherwise. On a VDI without GPU acceleration it works, just slower.

### Minutes and AI

- **Markdown, PDF and Word (.docx)** are generated in your browser and
  downloaded: no server is involved.
- For AI minutes, set the provider in *Settings* and paste its token: it is
  stored only in your browser and sent only to that provider. The provider
  must allow calls from the browser (CORS); if it does not, the app will
  tell you. A local provider such as Ollama or LM Studio also works.

### Install it and use it offline

1. Open the link in Chrome, Edge or Firefox.
2. Click the install icon in the address bar (or *Install app* in the
   menu).
3. From then on it opens in its own window and is already cached: you can
   open it without a network. Whisper models are downloaded on first use,
   so if you want to transcribe offline, download them before you lose the
   connection (the *Download* button in the model list).

### Limits of the web version

- On **macOS and iOS** system audio is only captured from the shared tab
  (browser limitation); use the desktop app to record the whole call.
- You need HTTPS for the browser to allow screen and microphone sharing
  (GitHub Pages provides it). If you open the page over **HTTP** on a local
  network, or use a browser without the audio APIs, you will see the *demo*
  notice and recording stays simulated.
- Storage is managed by the browser: clearing the site data deletes
  recordings, models and tokens.

## 9. Troubleshooting

| Symptom | Likely cause | Fix |
|---|---|---|
| *"Windows protected your PC"* when installing | SmartScreen has no reputation for the file | **More info → Run anyway**. See [docs/FIRMA-CODIGO.md](FIRMA-CODIGO.md) to sign the installer and remove the warning |
| The warning offers no "Run anyway" | Smart App Control is enforced on the machine | Only signing or an IT policy fixes it; diagnose with `scripts/diagnose-block.ps1` |
| *"This app has been blocked by your system administrator"* | AppLocker/WDAC policy | Have IT allow the install path, or sign the installer |
| App won't open or blank screen | WebView2 missing | Run the full installer or install the [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) |
| *"No audio output device available"* | No speakers/headphones connected | Connect an output device and retry |
| *"No audio input device available"* / *"No microphones detected"* | VM/VDI without a redirected mic, or Bluetooth in A2DP-only mode | See [No microphone on a VM or remote desktop](#no-microphone-on-a-vm-or-remote-desktop-rdpcitrivdi) |
| Recording is silent | Nothing was playing through the speakers | Play something while recording; check the output device |
| *"Missing the token for this provider"* | No token in Settings | Save the provider's token in **Settings** |
| *"The provider returned an error"* / model not found | The free model was renamed | Adjust **Base URL** and **model** in Settings |
| *"The model is not downloaded"* | Local model missing | Pick a model marked *"(downloads)"* and transcribe again |
| Transcription very slow | Large model on CPU | Use `small` or a cloud engine |
| *"ffmpeg failed"* | Sidecar missing | `./scripts/fetch-ffmpeg.ps1` and reinstall |
| PDF save error | Segoe UI/Arial font missing | Windows should have them; check `C:\Windows\Fonts` |
| Web version won't load | Browser cache | Hard-reload with Ctrl+Shift+R |

To validate an installation step by step, follow
[docs/PRUEBA-DE-HUMO.md](PRUEBA-DE-HUMO.md) (in Spanish).

### No microphone on a VM or remote desktop (RDP/Citrix/VDI)

*"No audio input device available (microphone)"* (or *"No microphones
detected"*) while the meeting audio plays fine means **the VM sees no
microphone at all**: your Bluetooth headset lives on the client and only
reaches the VM if the client **redirects (records) it**.

1. **Enable microphone recording on the client**:
   - **RDP (mstsc)**: *Show options → Local Resources → Remote audio →
     Remote audio recording → **Record from this computer***.
   - **Azure Virtual Desktop (Windows App)**: session settings →
     *Audio → Allow audio recording*.
   - **Citrix Workspace**: *Preferences → Audio → Allow microphone
     recording* (the HDX *Microphone audio redirection* policy must also
     be enabled on the delivery group).
   - **VMware Horizon**: *Client settings → Audio → Enable audio
     recording*.
2. **Bluetooth**: the headset pairs with the **client**, not the VM.
   Connect it in **Hands-free (HFP)** mode — in A2DP-only mode it has no
   microphone — and make it the **default recording device on the
   client** (RDP redirects the default one).
3. **Check inside the VM**: *Settings → System → Sound → Input* should
   list something like *"Microphone (Remote Desktop Device Redirection)"*.
   If it is **disabled**, enable it: only active inputs are listed.
4. In MinutasAI, check **Include the microphone**: the dropdown will show
   the redirected microphone, or **All devices (mix)** if there are
   several.

Meanwhile **you can keep recording system audio** (leave the microphone
unchecked): on a VDI that captures the remote meeting audio — everyone
else's voice — but not yours.

The error carries a diagnostic in the form `in=<n> [names]; out=<n>
[names]` listing every endpoint Windows sees: if `in=0` while `out>0`,
the problem is the client's recording redirection, not MinutasAI.

## 10. Privacy and security

- **Local by default**: recording, local Whisper transcription, and files
  stay on your machine.
- **Cloud only if you choose it**: the Groq/Hugging Face/OpenAI engines
  send the audio to the provider; the interface makes that clear when you
  select them.
- **Tokens** live in the Windows credential store (never in plain text and
  never in the portable folder).
- **Consent**: the app shows the recording notice persistently; telling the
  participants is your responsibility.
- The **web version** lives in your browser: recordings and models are
  stored in its own storage (IndexedDB and cache), and a token is only sent
  to the provider you choose in Settings.

## 11. Where data is stored

| Content | Installed | Portable |
|---|---|---|
| Recordings | `%APPDATA%\com.example.minutasai\recordings` | `data\recordings` |
| Transcripts (.txt/.srt) | `…\transcripts` | `data\transcripts` |
| Whisper models | `…\models` | `data\models` |
| Roles (.md) | `…\roles` | `data\roles` |
| History (SQLite) | `…\history.db` | `data\history.db` |
| Provider settings | `…\settings.json` | `data\settings.json` |
| Language | `…\lang.json` | `data\lang.json` |

Tokens are **not** in these folders: they live in the Windows credential
store.

The **web version** does not use those folders: recordings and transcripts
live in the browser's IndexedDB, Whisper models in its cache, and tokens in
`localStorage`; all of it is deleted when you clear the site data.

## 12. More information

- [docs/PRUEBA-DE-HUMO.md](PRUEBA-DE-HUMO.md) — installation validation
  manual (in Spanish).
- [docs/FIRMA-CODIGO.md](FIRMA-CODIGO.md) — code signing and
  SmartScreen/Smart App Control blocks (in Spanish).
- [docs/DIAGRAMAS.md](DIAGRAMAS.md) — architecture diagrams (in Spanish).
- [BACKLOG.md](../BACKLOG.md) — project status and pending items.
- [README.md](../README.md) — building from source (in Spanish).
