# MinutasAI · User Guide

Complete guide to using MinutasAI on Windows: record a meeting, transcribe
it, and generate role-based minutes. Also available in
[Spanish](GUIA-DE-USUARIO.md).

- **Web demo**: <https://dandemslay.github.io/minutasai-scaffol/>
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

## 8. Web version (demo)

<https://dandemslay.github.io/minutasai-scaffol/>

This is the same interface compiled for the browser, published on GitHub
Pages, so you can look around and try it without installing anything.

**What works in the demo:**

- Navigating the three steps and Settings.
- The language switcher (es/en) and persistence across reloads.
- History search and deleting the sample recordings.
- Creating, editing, and importing roles (stored in your browser).
- The full transcription and minutes flow **simulated** with sample data,
  including the progress bars.
- Exporting the minutes to **Markdown** (the file downloads) and printing.

**Simulated or unavailable:**

- **Recording**: the clock, level meter, and history work, but no real
  audio is captured.
- **Transcription**: returns a sample transcript; your file is not
  processed.
- **AI generation**: produces sample minutes; no provider is called.
- Exporting **.docx** and **.pdf**: shows a notice; only Markdown export
  is available in the demo.
- Any token you type is **never sent anywhere** (the demo only records
  that it exists), and no file leaves your browser: everything lives in
  `localStorage`.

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
| Web demo won't load | Browser cache | Hard-reload with Ctrl+Shift+R |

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
- The **web demo** sends nothing: it runs in the browser and uses
  `localStorage`.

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

## 12. More information

- [docs/PRUEBA-DE-HUMO.md](PRUEBA-DE-HUMO.md) — installation validation
  manual (in Spanish).
- [docs/FIRMA-CODIGO.md](FIRMA-CODIGO.md) — code signing and
  SmartScreen/Smart App Control blocks (in Spanish).
- [docs/DIAGRAMAS.md](DIAGRAMAS.md) — architecture diagrams (in Spanish).
- [BACKLOG.md](../BACKLOG.md) — project status and pending items.
- [README.md](../README.md) — building from source (in Spanish).
