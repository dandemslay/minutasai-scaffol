# Genera dist-portable/MinutasAI-portable.zip (Windows)
# Uso: ./scripts/make-portable.ps1            (compila y empaqueta)
#      ./scripts/make-portable.ps1 -SkipBuild (reutiliza una compilación existente)
param([switch]$SkipBuild)
$ErrorActionPreference = "Stop"

if (-not $SkipBuild) { npm run tauri build }

$out = "dist-portable/MinutasAI"
Remove-Item $out -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item "src-tauri/target/release/minutasai.exe" $out -Force
Copy-Item "src-tauri/target/release/ffmpeg.exe" $out -Force
New-Item "$out/portable.flag" -ItemType File -Force | Out-Null

# Tauri restaura el binario sin firmar despues de empaquetar (lo parchea
# entre MSI y NSIS), asi que el portable hay que firmarlo aparte.
if ($env:ARTIFACT_SIGNING_ENDPOINT) {
  & ./scripts/sign.ps1 -Path "$out/minutasai.exe"
}

Compress-Archive -Path $out -DestinationPath "dist-portable/MinutasAI-portable.zip" -Force
Write-Host "Listo: dist-portable/MinutasAI-portable.zip"
