import { spawn } from "node:child_process";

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

  console.log("Frontend runtime smoke test passed.");
} finally {
  if (server.exitCode === null) {
    server.kill();
  }
}
