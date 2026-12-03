<#
.SYNOPSIS
  Firma los binarios de MinutasAI con Azure Artifact Signing.

.DESCRIPTION
  Azure Artifact Signing (antes Azure Trusted Signing) permite firmar sin
  tener un certificado .pfx en el equipo: la clave privada vive en Azure y
  solo se usa a traves del servicio, con una identidad de Entra ID.

  Este script usa `artifact-signing-cli`, la herramienta que la propia
  documentacion de Tauri recomienda para firmar con Artifact Signing via
  `bundle > windows > signCommand`.

  Requisitos:
    - Artifact Signing Account + perfil de certificado en Azure
    - App Registration en Entra ID con el rol
      "Artifact Signing Certificate Profile Signer"
    - cargo install artifact-signing-cli
    - Azure CLI en el PATH

  Variables de entorno:
    AZURE_CLIENT_ID                        Client ID de la App Registration
    AZURE_TENANT_ID                        Tenant ID de Entra ID
    AZURE_CLIENT_SECRET                    Secreto de la App Registration
    AZURE_ARTIFACT_SIGNING_ACCOUNT         Nombre de la cuenta
    AZURE_ARTIFACT_SIGNING_CERTIFICATE_PROFILE  Nombre del perfil
    ARTIFACT_SIGNING_ENDPOINT              Endpoint regional, por ejemplo
                                            https://wus2.codesigning.azure.net

.EXAMPLE
  ./scripts/sign.ps1 -Path src-tauri/target/release/minutasai.exe

.EXAMPLE
  ./scripts/sign.ps1 -Path bundle\nsis\MinutasAI_0.1.0_x64-setup.exe
#>
param(
  [Parameter(Mandatory = $true)]
  [string]$Path,

  [string]$Description = "MinutasAI"
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path $Path)) {
  throw "No existe el archivo a firmar: $Path"
}

# --- Configuracion desde el entorno ----------------------------------------
$endpoint = $env:ARTIFACT_SIGNING_ENDPOINT
$account = $env:AZURE_ARTIFACT_SIGNING_ACCOUNT
$profile = $env:AZURE_ARTIFACT_SIGNING_CERTIFICATE_PROFILE

if (-not $endpoint -or -not $account -or -not $profile) {
  throw @"
Faltan las variables de Artifact Signing:
  ARTIFACT_SIGNING_ENDPOINT
  AZURE_ARTIFACT_SIGNING_ACCOUNT
  AZURE_ARTIFACT_SIGNING_CERTIFICATE_PROFILE

Revisa docs/FIRMA-CODIGO.md para crear los recursos en Azure.
"@
}

if (-not $env:AZURE_CLIENT_ID -or -not $env:AZURE_TENANT_ID -or -not $env:AZURE_CLIENT_SECRET) {
  throw @"
Faltan las credenciales de Entra ID:
  AZURE_CLIENT_ID, AZURE_TENANT_ID, AZURE_CLIENT_SECRET
"@
}

# --- Localizar la herramienta ------------------------------------------------
function Find-ArtifactSigningCli {
  $cmd = Get-Command artifact-signing-cli -ErrorAction SilentlyContinue
  if ($cmd) { return $cmd.Source }
  @(
    "$env:USERPROFILE\.cargo\bin\artifact-signing-cli.exe",
    "$env:LOCALAPPDATA\Programs\artifact-signing-cli\artifact-signing-cli.exe"
  ) | Where-Object { Test-Path $_ } | Select-Object -First 1
}

$cli = Find-ArtifactSigningCli
if (-not $cli) {
  throw @"
No se encontro 'artifact-signing-cli'. Instalalo con:

  cargo install artifact-signing-cli

o descarga el binario de
https://github.com/Levminer/artifact-signing-cli/releases
"@
}

# --- Localizar signtool ------------------------------------------------------
# La CLI usa una ruta fija del Windows SDK. Si no esta, se busca en el SDK
# instalado o en el paquete NuGet que se puede instalar sin permisos de
# administrador.
function Find-SignTool {
  if ($env:SIGNTOOL_PATH -and (Test-Path $env:SIGNTOOL_PATH)) {
    return $env:SIGNTOOL_PATH
  }

  $kits = (Get-ItemProperty "HKLM:\SOFTWARE\Microsoft\Windows Kits\Installed Roots" -ErrorAction SilentlyContinue).KitsRoot10
  if ($kits) {
    $found = Get-ChildItem "$kits\bin" -Directory -ErrorAction SilentlyContinue |
      Sort-Object Name -Descending |
      ForEach-Object { Join-Path $_.FullName "x64\signtool.exe" } |
      Where-Object { Test-Path $_ } |
      Select-Object -First 1
    if ($found) { return $found }
  }

  # Paquete NuGet: se puede instalar en el perfil del usuario, sin admin.
  $local = "$env:LOCALAPPDATA\Programs\windows-sdk-signtool\signtool.exe"
  if (Test-Path $local) { return $local }

  return $null
}

$signtool = Find-SignTool
if (-not $signtool) {
  throw @"
No se encontro 'signtool.exe'. Instala el Windows SDK o descarga el paquete
NuGet Microsoft.Windows.SDK.BuildTools y extrae bin/<version>/x64 en
%LOCALAPPDATA%\Programs\windows-sdk-signtool.
"@
}

# La CLI busca az.cmd en la ruta del SDK de Azure. Se usa la que haya en el
# PATH si no coincide.
if (-not $env:AZURE_CLI_PATH) {
  $az = Get-Command az -ErrorAction SilentlyContinue
  if ($az -and (Test-Path $az.Source)) {
    $env:AZURE_CLI_PATH = $az.Source
  }
}

Write-Host "Firmando $Path con Artifact Signing..."
$cliArgs = @(
  "--endpoint", $endpoint,
  "--account", $account,
  "--certificate", $profile,
  "--description", $Description,
  "--fd", "SHA256",
  "--tr", "http://timestamp.acs.microsoft.com",
  "--td", "SHA256",
  "--sign-tool-path", $signtool,
  $Path
)

& $cli @cliArgs

if ($LASTEXITCODE -ne 0) {
  throw "La firma fallo (codigo $LASTEXITCODE)"
}

Write-Host "Firmado: $Path"
