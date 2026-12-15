import { useEffect, useRef, useState } from "react";
import { invoke, isDemo, isWebApp, listen, onDragDrop, open, save } from "./backend";
import { LANG_LABEL, LANGS } from "./i18n";
import { I18nProvider, useI18n } from "./i18n-context";

type Tab = "grabar" | "transcribir" | "minuta" | "ajustes";
type Role = { file: string; id: string; name: string; content: string };
type Settings = { provider: string; base_url: string; model: string };
type ModelInfo = { id: string; label: string; installed: boolean };
type Segment = { start_ms: number; end_ms: number; text: string };
type Transcript = { text: string; segments: Segment[]; txt_path: string; srt_path: string };
type Recording = { id: number; name: string; path: string; duration_ms: number; created_at: number };
type SearchHit = Recording & { excerpt: string; transcript_path: string };

const MEDIA_RE = /\.(wav|mp3|m4a|flac|ogg|mp4|mkv|mov|webm)$/i;

/** Valor que pide todos los micrófonos (debe coincidir con MIC_ALL en audio.rs). */
const MIC_ALL = "@all";

function fmt(total: number) {
  const m = Math.floor(total / 60);
  const s = total % 60;
  return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

function Recorder({
  onFile,
  onUse,
}: {
  onFile: (path: string) => void;
  onUse: (path: string) => void;
}) {
  const { t, tError } = useI18n();
  const [recording, setRecording] = useState(false);
  const [secs, setSecs] = useState(0);
  const [file, setFile] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [history, setHistory] = useState<Recording[]>([]);
  const [hits, setHits] = useState<SearchHit[] | null>(null);
  const [query, setQuery] = useState("");
  const [level, setLevel] = useState(0);
  const [withMic, setWithMic] = useState(false);
  const [micDevice, setMicDevice] = useState("");
  const [micDevices, setMicDevices] = useState<string[]>([]);
  const timer = useRef<number | undefined>(undefined);

  useEffect(() => () => window.clearInterval(timer.current), []);

  // Micrófonos detectados, para el desplegable de selección.
  useEffect(() => {
    let disposed = false;
    invoke<string[]>("list_input_devices")
      .then((d) => !disposed && setMicDevices(d))
      .catch(() => {});
    return () => {
      disposed = true;
    };
  }, []);

  // Si el micrófono falla a mitad de la grabación (se desconectó, lo toma
  // otra app), Rust avisa con un código traducible.
  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    listen<string>("recording-error", (ev) => {
      if (!disposed) setError(tError(ev.payload));
    })
      .then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      })
      .catch(() => {});
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [tError]);

  // Nivel de audio en vivo (evento Rust, limitado a ~10/s).
  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    listen<number>("audio-level", (ev) => {
      if (!disposed) setLevel(ev.payload);
    })
      .then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      })
      .catch(() => {});
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  // Aviso cuando el usuario cambia de dispositivo de salida a mitad de la
  // grabación: la app reabre el loopback sobre el nuevo dispositivo.
  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    listen<string>("recording-device-changed", (ev) => {
      if (!disposed) setNotice(t("record.deviceChanged", { device: ev.payload }));
    })
      .then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      })
      .catch(() => {});
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [t]);

  async function refreshHistory() {
    try {
      setHistory(await invoke<Recording[]>("list_recordings"));
    } catch {
      /* el historial es opcional */
    }
  }

  // Búsqueda por texto en el historial (nombre y transcripción).
  useEffect(() => {
    const q = query.trim();
    if (!q) {
      setHits(null);
      return;
    }
    let disposed = false;
    const id = window.setTimeout(() => {
      invoke<SearchHit[]>("search_recordings", { query: q })
        .then((r) => !disposed && setHits(r))
        .catch(() => !disposed && setHits([]));
    }, 250);
    return () => {
      disposed = true;
      window.clearTimeout(id);
    };
  }, [query]);

  useEffect(() => {
    refreshHistory();
  }, []);

  async function start() {
    setError(null);
    try {
      const path = await invoke<string>("start_recording", {
        withMic,
        // "" = micrófono por defecto; MIC_ALL = todos (mezcla).
        micDevice: withMic ? micDevice || undefined : undefined,
      });
      setFile(path);
      setSecs(0);
      setLevel(0);
      setRecording(true);
      timer.current = window.setInterval(() => setSecs((s) => s + 1), 1000);
    } catch (e) {
      setError(tError(e));
    }
  }

  async function stop() {
    window.clearInterval(timer.current);
    try {
      const path = await invoke<string>("stop_recording");
      setFile(path);
      onFile(path);
      refreshHistory();
    } catch (e) {
      setError(tError(e));
    }
    setRecording(false);
    setLevel(0);
  }

  async function remove(id: number) {
    try {
      await invoke("delete_recording", { id });
      setHistory((h) => h.filter((r) => r.id !== id));
    } catch (e) {
      setError(tError(e));
    }
  }

  return (
    <section>
      <h2>{t("record.title")}</h2>
      <p className="muted">{t("record.description")}</p>
      {recording && (
        <p className="consent" role="status">
          {t("record.consent")}
          {withMic && t("record.consentMic")}
        </p>
      )}
      <div className={`clock ${recording ? "live" : ""}`}>
        <span className="dot" aria-hidden="true" />
        <span className="time">{fmt(secs)}</span>
      </div>
      {recording && (
        <div
          className="meter"
          role="meter"
          aria-label={t("record.meter")}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={Math.round(level * 100)}
        >
          <span
            className={`meter-fill ${level > 0.85 ? "hot" : ""}`}
            style={{ width: `${Math.max(level * 100, 1)}%` }}
          />
        </div>
      )}
      {recording ? (
        <button className="btn stop" onClick={stop}>{t("record.stop")}</button>
      ) : (
        <>
          <label className="check">
            <input
              type="checkbox"
              checked={withMic}
              onChange={(e) => setWithMic(e.target.checked)}
            />
            <span>{t("record.withMic")}</span>
          </label>
          {withMic && (
            <>
              <label>
                {t("record.micDevice")}
                <select
                  value={micDevice}
                  onChange={(e) => setMicDevice(e.target.value)}
                >
                  <option value="">{t("record.micDefault")}</option>
                  {micDevices.map((d) => (
                    <option key={d} value={d}>
                      {d}
                    </option>
                  ))}
                  <option value={MIC_ALL}>{t("record.micAll")}</option>
                </select>
              </label>
              {micDevices.length === 0 && (
                <>
                  <p className="muted">{t("record.micNone")}</p>
                  <p className="muted">{t("record.micNoneHint")}</p>
                </>
              )}
            </>
          )}
          <button className="btn rec" onClick={start}>{t("record.start")}</button>
        </>
      )}
      {file && <p className="path">{t("record.file", { path: file })}</p>}
      {notice && <p role="status">{notice}</p>}
      {error && <p className="error">{error}</p>}

      {(history.length > 0 || hits) && (
        <div className="history">
          <h3>{t("record.history")}</h3>
          <input
            className="search"
            type="search"
            placeholder={t("record.searchPlaceholder")}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            aria-label={t("record.searchPlaceholder")}
          />
          {hits !== null && (
            <p className="muted">
              {hits.length === 0
                ? t("record.searchEmpty")
                : hits.length === 1
                  ? t("record.searchResultsOne")
                  : t("record.searchResults", { n: hits.length })}
            </p>
          )}
          <ul>
            {(hits ?? history.map((r) => ({ ...r, excerpt: "", transcript_path: "" }))).map((r) => (
              <li key={r.id}>
                <span className="h-name">{r.name}</span>
                <span className="h-meta">
                  {fmt(Math.round(r.duration_ms / 1000))} ·{" "}
                  {new Date(r.created_at * 1000).toLocaleString()}
                </span>
                <button className="btn small" onClick={() => onUse(r.path)}>
                  {t("record.transcribe")}
                </button>
                <button className="btn small" onClick={() => remove(r.id)}>
                  {t("record.delete")}
                </button>
                {r.excerpt && <p className="h-excerpt">{r.excerpt}</p>}
              </li>
            ))}
          </ul>
        </div>
      )}
    </section>
  );
}

function stamp(ms: number) {
  return fmt(Math.floor(ms / 1000));
}

function Transcribe({
  initialFile,
  onDone,
}: {
  initialFile: string | null;
  onDone: (t: Transcript) => void;
}) {
  const { t, tError } = useI18n();
  const [file, setFile] = useState<string | null>(initialFile);
  const [models, setModels] = useState<ModelInfo[]>([]);
  const [model, setModel] = useState("small");
  const [language, setLanguage] = useState("es");
  const [engine, setEngine] = useState("local");
  const [status, setStatus] = useState("");
  const [pct, setPct] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [cancelling, setCancelling] = useState(false);
  const [result, setResult] = useState<Transcript | null>(null);
  const busy = status !== "";

  async function refreshModels() {
    setModels(await invoke<ModelInfo[]>("list_models"));
  }

  // Archivo soltado con el ratón (drag & drop) desde cualquier pestaña.
  useEffect(() => {
    if (initialFile) setFile(initialFile);
  }, [initialFile]);

  useEffect(() => {
    refreshModels().catch((e) => setError(tError(e)));
    const off = listen<{ id: string; downloaded: number; total: number }>("model-progress", (ev) => {
      const { downloaded, total } = ev.payload;
      setPct(total > 0 ? Math.round((downloaded / total) * 100) : null);
    });
    const off2 = listen<{ done: number; total: number }>("transcribe-progress", (ev) => {
      const { done, total } = ev.payload;
      if (total > 0) setPct(Math.round((done / total) * 100));
    });
    return () => {
      off.then((fn) => fn());
      off2.then((fn) => fn());
    };
  }, []);

  async function choose() {
    const picked = await open({
      multiple: false,
      filters: [
        {
          name: t("transcribe.filter"),
          extensions: ["wav", "mp3", "m4a", "flac", "ogg", "mp4", "mkv", "mov", "webm"],
        },
      ],
    });
    if (typeof picked === "string") setFile(picked);
  }

  async function run() {
    if (!file) return;
    setError(null);
    setNotice(null);
    setResult(null);
    setCancelling(false);
    try {
      if (engine === "local" && !models.find((m) => m.id === model)?.installed) {
        setStatus(t("transcribe.statusDownload"));
        setPct(0);
        await invoke("download_model", { id: model });
        await refreshModels();
        setPct(null);
      }
      setStatus(t("transcribe.statusPrepare"));
      const wav = await invoke<string>("prepare_audio", { input: file });
      let out: Transcript;
      if (engine === "local") {
        setStatus(t("transcribe.statusLocal"));
        out = await invoke<Transcript>("transcribe", { audioPath: wav, model, language });
      } else {
        setStatus(t("transcribe.statusCloud"));
        out = await invoke<Transcript>("transcribe_api", { audioPath: wav, engine, language });
      }
      setResult(out);
      onDone(out);
    } catch (e) {
      const msg = tError(e);
      if (msg.includes(t("error.transcriptionCancelled"))) setNotice(msg);
      else setError(msg);
    } finally {
      setStatus("");
      setPct(null);
      setCancelling(false);
    }
  }

  async function cancel() {
    setCancelling(true);
    try {
      await invoke("cancel_transcription");
    } catch (e) {
      setError(tError(e));
      setCancelling(false);
    }
  }

  return (
    <section>
      <h2>{t("transcribe.title")}</h2>
      <p className="muted">{t("transcribe.description")}</p>
      <div className="row">
        <button className="btn" onClick={choose} disabled={busy}>{t("transcribe.choose")}</button>
        <span className="path">{file ?? t("transcribe.noFile")}</span>
      </div>
      <label>{t("transcribe.engine")}
        <select value={engine} onChange={(e) => setEngine(e.target.value)} disabled={busy}>
          <option value="local">{t("transcribe.engineLocal")}</option>
          <option value="groq">{t("transcribe.engineCloud", { name: "Groq" })}</option>
          <option value="huggingface">{t("transcribe.engineCloud", { name: "Hugging Face" })}</option>
          <option value="openai">{t("transcribe.enginePaid", { name: "OpenAI" })}</option>
        </select>
      </label>
      {engine !== "local" && (
        <p className="muted">{t("transcribe.engineNote")}</p>
      )}
      <div className="row two">
        {engine === "local" ? <label>{t("transcribe.model")}
          <select value={model} onChange={(e) => setModel(e.target.value)} disabled={busy}>
            {models.map((m) => (
              <option key={m.id} value={m.id}>
                {m.installed ? m.label : t("transcribe.modelDownload", { label: m.label })}
              </option>
            ))}
          </select>
        </label> : <div />}
        <label>{t("transcribe.language")}
          <select value={language} onChange={(e) => setLanguage(e.target.value)} disabled={busy}>
            <option value="es">Español</option>
            <option value="en">English</option>
            <option value="auto">{t("transcribe.languageAuto")}</option>
          </select>
        </label>
      </div>
      <button className="btn rec" onClick={run} disabled={busy || !file}>{t("transcribe.run")}</button>
      {busy && (
        <div className="progress" role="status">
          <div className="bar">
            <div className="fill" style={{ width: `${pct ?? 0}%` }} />
          </div>
          <span className="pct">{pct !== null ? `${pct}%` : "…"}</span>
          <button className="btn" onClick={cancel} disabled={cancelling}>
            {cancelling ? t("transcribe.cancelling") : t("transcribe.cancel")}
          </button>
        </div>
      )}
      {busy && <p className="muted">{status}</p>}
      {error && <p className="error">{error}</p>}
      {notice && <p role="status">{notice}</p>}
      {result && (
        <>
          <p className="path">
            {t("transcribe.saved", { txt: result.txt_path, srt: result.srt_path })}
          </p>
          <ul className="segments">
            {result.segments.map((s, i) => (
              <li key={i}>
                <time>{stamp(s.start_ms)}</time>
                <span>{s.text}</span>
              </li>
            ))}
          </ul>
        </>
      )}
    </section>
  );
}

const PRESETS: Record<string, { label: string; base_url: string; model: string; needsToken: boolean }> = {
  groq: { label: "Groq", base_url: "https://api.groq.com/openai/v1", model: "llama-3.3-70b-versatile", needsToken: true },
  gemini: { label: "Google Gemini", base_url: "https://generativelanguage.googleapis.com/v1beta/openai", model: "gemini-2.5-flash", needsToken: true },
  openai: { label: "OpenAI (de pago)", base_url: "https://api.openai.com/v1", model: "gpt-4o-mini", needsToken: true },
  openrouter: { label: "OpenRouter", base_url: "https://openrouter.ai/api/v1", model: "meta-llama/llama-3.3-70b-instruct:free", needsToken: true },
  huggingface: { label: "Hugging Face", base_url: "https://router.huggingface.co/v1", model: "meta-llama/Llama-3.3-70B-Instruct", needsToken: true },
  ollama: { label: "Ollama (local)", base_url: "http://localhost:11434/v1", model: "llama3.1", needsToken: false },
  lmstudio: { label: "LM Studio (local)", base_url: "http://localhost:1234/v1", model: "", needsToken: false },
  custom: { label: "Personalizado", base_url: "", model: "", needsToken: true },
};

const stripFront = (t: string) => t.replace(/^---[\s\S]*?---\s*/, "");
const slug = (t: string) =>
  t.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");

function SettingsPanel() {
  const { t, tError } = useI18n();
  const [s, setS] = useState<Settings>({ provider: "groq", base_url: PRESETS.groq.base_url, model: PRESETS.groq.model });
  const [hasToken, setHasToken] = useState(false);
  const [token, setToken] = useState("");
  const [msg, setMsg] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    invoke<Settings>("get_settings")
      .then((v) => v.provider && setS(v))
      .catch((e) => setError(tError(e)));
  }, []);

  useEffect(() => {
    invoke<boolean>("has_token", { provider: s.provider })
      .then(setHasToken)
      .catch(() => setHasToken(false));
  }, [s.provider]);

  function changeProvider(id: string) {
    const p = PRESETS[id];
    setS({ provider: id, base_url: p.base_url, model: p.model });
    setMsg(null);
  }

  async function saveAll() {
    setError(null);
    try {
      await invoke("save_settings", { settings: s });
      if (token) {
        await invoke("save_token", { provider: s.provider, token });
        setToken("");
        setHasToken(true);
      }
      setMsg(t("settings.saved"));
    } catch (e) {
      setError(tError(e));
    }
  }

  async function removeToken() {
    try {
      await invoke("delete_token", { provider: s.provider });
      setHasToken(false);
      setMsg(t("settings.tokenDeleted"));
    } catch (e) {
      setError(tError(e));
    }
  }

  const needsToken = PRESETS[s.provider]?.needsToken ?? true;

  return (
    <section>
      <h2>{t("settings.title")}</h2>
      <p className="muted">{t("settings.description")}</p>
      <label>{t("settings.provider")}
        <select value={s.provider} onChange={(e) => changeProvider(e.target.value)}>
          {Object.entries(PRESETS).map(([id, p]) => (
            <option key={id} value={id}>
              {id === "custom" ? t("settings.providerCustom") : p.label}
            </option>
          ))}
        </select>
      </label>
      <label>{t("settings.baseUrl")}
        <input value={s.base_url} onChange={(e) => setS({ ...s, base_url: e.target.value })} />
      </label>
      <label>{t("settings.model")}
        <input value={s.model} onChange={(e) => setS({ ...s, model: e.target.value })} />
      </label>
      {needsToken && (
        <label>{t("settings.token")}
          <input
            type="password"
            autoComplete="off"
            value={token}
            placeholder={hasToken ? t("settings.tokenStored") : t("settings.tokenPlaceholder")}
            onChange={(e) => setToken(e.target.value)}
          />
        </label>
      )}
      <div className="row">
        <button className="btn rec" onClick={saveAll}>{t("settings.save")}</button>
        {needsToken && hasToken && <button className="btn" onClick={removeToken}>{t("settings.deleteToken")}</button>}
      </div>
      {/* En la versión web no hay almacén de credenciales: el token vive en el navegador. */}
      <p className="muted">{t(isDemo ? "settings.tokenNoteWeb" : "settings.tokenNote")}</p>
      {msg && <p role="status">{msg}</p>}
      {error && <p className="error">{error}</p>}
    </section>
  );
}

function Minutes({
  transcript,
  minutes,
  setMinutes,
}: {
  transcript: Transcript | null;
  minutes: string;
  setMinutes: (m: string) => void;
}) {
  const { t, tError, lang } = useI18n();
  const [roles, setRoles] = useState<Role[]>([]);
  const [selected, setSelected] = useState("");
  const [prompt, setPrompt] = useState("");
  const [text, setText] = useState(transcript?.text ?? "");
  const [settings, setSettings] = useState<Settings | null>(null);
  const [newName, setNewName] = useState("");
  const [busy, setBusy] = useState(false);
  const [step, setStep] = useState<{ done: number; total: number } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  async function loadRoles(select?: string) {
    const r = await invoke<Role[]>("list_roles");
    setRoles(r);
    const pick = r.find((x) => x.file === select) ?? r[0];
    if (pick) {
      setSelected(pick.file);
      setPrompt(pick.content);
    }
  }

  useEffect(() => {
    loadRoles().catch((e) => setError(tError(e)));
    invoke<Settings>("get_settings").then(setSettings).catch(() => setSettings(null));
    const off = listen<{ done: number; total: number }>("minutes-progress", (ev) => setStep(ev.payload));
    return () => {
      off.then((fn) => fn());
    };
  }, []);

  useEffect(() => {
    if (transcript) setText(transcript.text);
  }, [transcript]);

  function pick(file: string) {
    setSelected(file);
    setPrompt(roles.find((r) => r.file === file)?.content ?? "");
  }

  async function saveRole() {
    try {
      await invoke("save_role", { file: selected, content: prompt });
      await loadRoles(selected);
      setNotice(t("minutes.roleSaved"));
    } catch (e) {
      setError(tError(e));
    }
  }

  async function createRole() {
    const file = slug(newName);
    if (!file) return;
    const content =
      lang === "en"
        ? `---\nid: ${file}\nnombre: ${newName.trim()}\n---\nYou are a ${newName.trim()}. From the transcript, generate minutes in English with:\n## Summary\n## Decisions\n## Actions (owner and date)\nDo not invent data that is not in the transcript.\n`
        : `---\nid: ${file}\nnombre: ${newName.trim()}\n---\nEres un ${newName.trim()}. A partir de la transcripción genera una minuta en español con:\n## Resumen\n## Decisiones\n## Acciones (responsable y fecha)\nNo inventes datos que no estén en la transcripción.\n`;
    try {
      await invoke("save_role", { file, content });
      await loadRoles(file);
      setNewName("");
    } catch (e) {
      setError(tError(e));
    }
  }

  async function importRole() {
    const picked = await open({
      multiple: false,
      filters: [{ name: t("minutes.roleFilter"), extensions: ["md"] }],
    });
    if (typeof picked !== "string") return;
    try {
      const file = await invoke<string>("import_role", { path: picked });
      await loadRoles(file);
    } catch (e) {
      setError(tError(e));
    }
  }

  async function generate() {
    if (!settings?.provider) {
      setError(t("minutes.needsProvider"));
      return;
    }
    setError(null);
    setNotice(null);
    setBusy(true);
    setStep(null);
    try {
      const out = await invoke<string>("generate_minutes", {
        transcript: text,
        rolePrompt: stripFront(prompt),
        provider: settings.provider,
        baseUrl: settings.base_url,
        model: settings.model,
        lang,
      });
      setMinutes(out);
    } catch (e) {
      setError(tError(e));
    } finally {
      setBusy(false);
      setStep(null);
    }
  }

  async function exportAs(ext: "md" | "docx" | "pdf") {
    const path = await save({
      defaultPath: `minuta.${ext}`,
      filters: [
        {
          name: ext === "md" ? "Markdown" : ext === "pdf" ? "PDF" : "Word",
          extensions: [ext],
        },
      ],
    });
    if (!path) return;
    try {
      await invoke("export_minutes", { path, content: minutes });
      setNotice(t("minutes.savedAt", { path }));
    } catch (e) {
      setError(tError(e));
    }
  }

  async function copy() {
    await navigator.clipboard.writeText(minutes);
    setNotice(t("minutes.copied"));
  }

  return (
    <section>
      <h2>{t("minutes.title")}</h2>
      <label>{t("minutes.role")}
        <select value={selected} onChange={(e) => pick(e.target.value)}>
          {roles.map((r) => (
            <option key={r.file} value={r.file}>{r.name}</option>
          ))}
        </select>
      </label>
      <label>{t("minutes.roleInstructions")}
        <textarea rows={8} value={prompt} onChange={(e) => setPrompt(e.target.value)} />
      </label>
      <div className="row">
        <button className="btn" onClick={saveRole}>{t("minutes.saveRole")}</button>
        <button className="btn" onClick={importRole}>{t("minutes.importRole")}</button>
      </div>
      <div className="row">
        <input
          className="grow"
          placeholder={t("minutes.newRoleName")}
          value={newName}
          onChange={(e) => setNewName(e.target.value)}
        />
        <button className="btn" onClick={createRole} disabled={!slug(newName)}>{t("minutes.createRole")}</button>
      </div>
      <label>{t("minutes.transcript")}
        <textarea rows={8} value={text} onChange={(e) => setText(e.target.value)} />
      </label>
      <button className="btn rec" onClick={generate} disabled={busy || !text.trim()}>{t("minutes.generate")}</button>
      {busy && (
        <p className="muted" role="status">
          {step && step.total > 1
            ? step.done < step.total - 1
              ? t("minutes.progressChunk", { n: step.done + 1, total: step.total - 1 })
              : t("minutes.progressMerge")
            : t("minutes.progressStart")}
        </p>
      )}
      {error && <p className="error">{error}</p>}
      {notice && <p role="status">{notice}</p>}
      {minutes && (
        <>
          <label>{t("minutes.result")}
            <textarea rows={14} value={minutes} onChange={(e) => setMinutes(e.target.value)} />
          </label>
          <div className="row">
            <button className="btn" onClick={copy}>{t("minutes.copy")}</button>
            <button className="btn" onClick={() => exportAs("md")}>{t("minutes.saveMd")}</button>
            <button className="btn" onClick={() => exportAs("docx")}>{t("minutes.saveDocx")}</button>
            <button className="btn" onClick={() => exportAs("pdf")}>{t("minutes.savePdf")}</button>
            <button className="btn" onClick={() => window.print()}>{t("minutes.print")}</button>
          </div>
        </>
      )}
    </section>
  );
}

export default function App() {
  return (
    <I18nProvider>
      <Shell />
    </I18nProvider>
  );
}

function Shell() {
  const { t, lang, setLang } = useI18n();
  const [tab, setTab] = useState<Tab>("grabar");
  const [lastFile, setLastFile] = useState<string | null>(null);
  const [transcript, setTranscript] = useState<Transcript | null>(null);
  const [minutes, setMinutes] = useState("");

  const steps: { id: Tab; label: string; hint: string }[] = [
    { id: "grabar", label: t("tab.record"), hint: t("tab.record.hint") },
    { id: "transcribir", label: t("tab.transcribe"), hint: t("tab.transcribe.hint") },
    { id: "minuta", label: t("tab.minutes"), hint: t("tab.minutes.hint") },
  ];

  // Archivos soltados sobre la ventana: van directo a Transcribir.
  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    onDragDrop((paths) => {
      if (disposed) return;
      const path = paths.find((p) => MEDIA_RE.test(p));
      if (path) {
        setLastFile(path);
        setTab("transcribir");
      }
    })
      .then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      })
      .catch(() => {});
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  return (
    <>
    {isDemo && (
      <p className="demo-banner" role="status">
        {/* Sin APIs de audio (navegador antiguo o HTTP) no se puede grabar:
            avisamos en vez de prometer grabación real. */}
        {t(isWebApp ? "demo.banner" : "demo.bannerSimulated")}{" "}
        <a
          href="https://github.com/dandemslay/minutasai-scaffol/blob/development/docs/GUIA-DE-USUARIO.md"
          target="_blank"
          rel="noreferrer"
        >
          {t("demo.manual")}
        </a>
        {" · "}
        <a href="https://github.com/dandemslay/minutasai-scaffol/releases" target="_blank" rel="noreferrer">
          {t("demo.download")}
        </a>
      </p>
    )}
    <div className="shell">
      <nav aria-label={t("app.steps")}>
        <h1>{t("app.title")}</h1>
        <ol>
          {steps.map((s, i) => (
            <li key={s.id}>
              <button className={tab === s.id ? "on" : ""} onClick={() => setTab(s.id)}>
                <span className="n">{i + 1}</span>
                <span>
                  <strong>{s.label}</strong>
                  <small>{s.hint}</small>
                </span>
              </button>
            </li>
          ))}
        </ol>
        <button className={`side ${tab === "ajustes" ? "on" : ""}`} onClick={() => setTab("ajustes")}>
          <strong>{t("app.settings")}</strong>
          <small>{t("app.settings.hint")}</small>
        </button>
        <label className="lang">
          <span>{t("app.language")}</span>
          <select
            value={lang}
            onChange={(e) => setLang(e.target.value as "es" | "en")}
            aria-label={t("app.language")}
          >
            {LANGS.map((l) => (
              <option key={l} value={l}>{LANG_LABEL[l]}</option>
            ))}
          </select>
        </label>
      </nav>
      <main>
        {tab === "grabar" && (
          <Recorder
            onFile={setLastFile}
            onUse={(p) => {
              setLastFile(p);
              setTab("transcribir");
            }}
          />
        )}
        {tab === "transcribir" && <Transcribe initialFile={lastFile} onDone={setTranscript} />}
        {tab === "minuta" && <Minutes transcript={transcript} minutes={minutes} setMinutes={setMinutes} />}
        {tab === "ajustes" && <SettingsPanel />}
      </main>
    </div>
    <div className="print-area">{minutes}</div>
    </>
  );
}
