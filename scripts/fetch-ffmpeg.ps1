# Descarga ffmpeg (build LGPL) y lo deja como sidecar de Tauri en src-tauri/binaries
$ErrorActionPreference = "Stop"
$triple = ((rustc -vV | Select-String "host:").ToString() -split " ")[1].Trim()
$dest = "src-tauri/binaries"
New-Item -ItemType Directory -Force $dest | Out-Null

$zip = Join-Path $env:TEMP "ffmpeg.zip"
$tmp = Join-Path $env:TEMP "ffmpeg-extract"
Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
Invoke-WebRequest "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-lgpl.zip" -OutFile $zip
Expand-Archive $zip $tmp

$exe = Get-ChildItem $tmp -Recurse -Filter ffmpeg.exe | Select-Object -First 1
Copy-Item $exe.FullName "$dest/ffmpeg-$triple.exe" -Force
Write-Host "Listo: $dest/ffmpeg-$triple.exe"
