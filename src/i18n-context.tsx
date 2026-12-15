import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import { invoke } from "./backend";
import { LANGS, t, tError, type Lang, type MsgKey } from "./i18n";

const STORAGE_KEY = "minutasai.lang";

type I18nValue = {
  lang: Lang;
  setLang: (lang: Lang) => void;
  /** Texto de la interfaz en el idioma activo. */
  t: (key: MsgKey, vars?: Record<string, string | number>) => string;
  /** Error de Rust (o excepción) traducido al idioma activo. */
  tError: (raw: unknown) => string;
};

const I18nContext = createContext<I18nValue | null>(null);

/** Idioma guardado en el disco de la app (no en el navegador). */
async function loadLang(): Promise<Lang> {
  try {
    const saved = await invoke<string | null>("get_lang");
    if (saved && (LANGS as string[]).includes(saved)) return saved as Lang;
  } catch {
    /* sin ajustes guardados: usamos el idioma del sistema */
  }
  const browser = typeof navigator !== "undefined" ? navigator.language : "es";
  return browser.toLowerCase().startsWith("en") ? "en" : "es";
}
export function I18nProvider({ children }: { children: ReactNode }) {
  const [lang, setLangState] = useState<Lang>("es");

  useEffect(() => {
    loadLang().then(setLangState);
  }, []);

  const setLang = useCallback((next: Lang) => {
    setLangState(next);
    localStorage.setItem(STORAGE_KEY, next);
    invoke("set_lang", { lang: next }).catch(() => {
      /* si no se puede guardar, el idioma sigue activo en esta sesión */
    });
  }, []);

  // El atributo `lang` del `<html>` lo fija el HTML al cargar; aquí lo
  // acompañamos cuando el usuario cambia de idioma. Sin esto un lector de
  // pantalla (y el buscador) seguiría anunciando el idioma inicial.
  useEffect(() => {
    document.documentElement.lang = lang;
  }, [lang]);

  const value = useMemo<I18nValue>(
    () => ({
      lang,
      setLang,
      t: (key, vars) => t(lang, key, vars),
      tError: (raw) => tError(lang, raw instanceof Error ? raw.message : String(raw)),
    }),
    [lang, setLang],
  );

  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
}

export function useI18n(): I18nValue {
  const ctx = useContext(I18nContext);
  if (!ctx) throw new Error("useI18n debe usarse dentro de I18nProvider");
  return ctx;
}
