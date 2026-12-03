import { spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");

/**
 * Comprueba que todos los códigos de error de Rust tienen traducción en la
 * interfaz. Si se añade un código en Rust y se olvida en i18n.ts, la interfaz
 * mostraría el mensaje en español aunque el usuario elija inglés.
 */
function checkErrorCodes() {
  const rust = readFileSync(join(root, "src-tauri", "src", "errors.rs"), "utf8");
  const i18n = readFileSync(join(root, "src", "i18n.ts"), "utf8");

  const codes = [...rust.matchAll(/pub const [A-Z_]+: &str = "([a-z_]+)"/g)].map((m) => m[1]);
  const translated = new Set([...i18n.matchAll(/^\s+([a-z_]+): "error\./gm)].map((m) => m[1]));

  const missing = codes.filter((c) => !translated.has(c));
  if (missing.length > 0) {
    throw new Error(`Error codes without translation in i18n.ts: ${missing.join(", ")}`);
  }
  return codes.length;
}

/** Comprueba que las dos tablas de idioma tienen las mismas claves. */
function checkSameKeys() {
  const src = readFileSync(join(root, "src", "i18n.ts"), "utf8");
  const esBlock = src.slice(src.indexOf("const es = {"), src.indexOf("const en:"));
  const enBlock = src.slice(src.indexOf("const en:"), src.indexOf("/** Código de error"));

  const esKeys = [...esBlock.matchAll(/^\s+"([\w.]+)":/gm)].map((m) => m[1]);
  const enKeys = [...enBlock.matchAll(/^\s+"([\w.]+)":/gm)].map((m) => m[1]);

  const missingInEn = esKeys.filter((k) => !enKeys.includes(k));
  const missingInEs = enKeys.filter((k) => !esKeys.includes(k));
  if (missingInEn.length > 0 || missingInEs.length > 0) {
    throw new Error(
      `Translation keys out of sync. Missing in en: ${missingInEn.join(", ") || "none"}; missing in es: ${missingInEs.join(", ") || "none"}`,
    );
  }
  return esKeys.length;
}

const origin = "http://127.0.0.1:4173";
const server = spawn(
  process.execPath,
  ["node_modules/vite/bin/vite.js", "preview", "--host", "127.0.0.1", "--port", "4173", "--strictPort"],
  { stdio: "inherit" },
);

try {
  let page;
  for (let attempt = 0; attempt < 30; attempt += 1) {
    if (server.exitCode !== null) {
      throw new Error(`Vite preview exited with code ${server.exitCode}`);
    }

    try {
      page = await fetch(origin, { signal: AbortSignal.timeout(1000) });
      break;
    } catch {
      await new Promise((resolve) => setTimeout(resolve, 500));
    }
  }

  if (!page?.ok) {
    throw new Error(`Built app did not respond successfully at ${origin}`);
  }

  const html = await page.text();
  const scriptPath = html.match(/<script[^>]+src="([^"]+)"/)?.[1];
  if (!html.includes("<div id=\"root\"></div>") || !scriptPath) {
    throw new Error("Built app HTML is missing its mount point or JavaScript bundle");
  }

  const bundleResponse = await fetch(new URL(scriptPath, origin));
  if (!bundleResponse.ok) {
    throw new Error(`JavaScript bundle returned HTTP ${bundleResponse.status}`);
  }

  const bundle = await bundleResponse.text();
  if (!bundle.includes("MinutasAI") || !bundle.includes("Iniciar grabación")) {
    throw new Error("JavaScript bundle is missing expected application content");
  }
  // La interfaz debe traer los dos idiomas.
  if (!bundle.includes("Start recording") || !bundle.includes("Iniciar grabación")) {
    throw new Error("JavaScript bundle is missing one of the interface languages");
  }

  const codeCount = checkErrorCodes();
  const keyCount = checkSameKeys();
  console.log(`i18n check passed (${codeCount} error codes, ${keyCount} translated keys).`);
  console.log("Frontend runtime smoke test passed.");
} finally {
  if (server.exitCode === null) {
    server.kill();
  }
}
