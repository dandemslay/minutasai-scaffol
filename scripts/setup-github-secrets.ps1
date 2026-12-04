<#
.SYNOPSIS
  Crea los secretos y las variables de GitHub que necesita la firma.

.DESCRIPTION
  La firma en el release usa Azure Artifact Signing. GitHub guarda las
  credenciales como secretos y los datos de la cuenta como variables.

  Este script los crea con la CLI de GitHub:

    - secretos : AZURE_CLIENT_ID, AZURE_TENANT_ID, AZURE_CLIENT_SECRET
    - variables: ARTIFACT_SIGNING_ENDPOINT, AZURE_ARTIFACT_SIGNING_ACCOUNT,
                 AZURE_ARTIFACT_SIGNING_CERTIFICATE_PROFILE

  Los valores se leen del entorno para que no queden en el historial del
  shell.

.EXAMPLE
  $env:AZURE_CLIENT_ID = "..."
  $env:AZURE_CLIENT_SECRET = "..."
  ./scripts/setup-github-secrets.ps1 -Endpoint https://eastus.codesigning.azure.net
#>
param(
  [string]$Endpoint = "https://eastus.codesigning.azure.net",
  [string]$Account = "minutasaisigning",
  [string]$Profile = "minutasai",
  [string]$Repository = ""
)

$ErrorActionPreference = "Stop"

if (-not (Get-Command gh -ErrorAction SilentlyContinue)) {
  throw "No se encontro 'gh'. Instala GitHub CLI: https://cli.github.com"
}

$repo = if ($Repository) { $Repository } else { gh repo view --json nameWithOwner -q .nameWithOwner }
if (-not $repo) {
  throw "No se pudo deducir el repositorio. Usa -Repository."
}

# --- Secretos ----------------------------------------------------------------
$secrets = @{
  "AZURE_CLIENT_ID"     = $env:AZURE_CLIENT_ID
  "AZURE_CLIENT_SECRET" = $env:AZURE_CLIENT_SECRET
  "AZURE_TENANT_ID"     = $env:AZURE_TENANT_ID
}

foreach ($name in $secrets.Keys) {
  $value = $secrets[$name]
  if (-not $value) {
    throw "Falta la variable de entorno $name"
  }
  Write-Host "Secreto: $name"
  $value | gh secret set $name --repo $repo
}

# --- Variables ---------------------------------------------------------------
$variables = @{
  "ARTIFACT_SIGNING_ENDPOINT"               = $Endpoint
  "AZURE_ARTIFACT_SIGNING_ACCOUNT"          = $Account
  "AZURE_ARTIFACT_SIGNING_CERTIFICATE_PROFILE" = $Profile
}

foreach ($name in $variables.Keys) {
  Write-Host "Variable: $name = $($variables[$name])"
  # 'gh variable set' toma el valor por la entrada estandar, no como argumento.
  $variables[$name] | gh variable set $name --repo $repo
}

Write-Host ""
Write-Host "Listo en $repo" -ForegroundColor Green
Write-Host ""
Write-Host "Para publicar un release firmado:"
Write-Host "  git tag v0.1.0"
Write-Host "  git push origin v0.1.0"
Write-Host ""
Write-Host "El workflow 'release' firma los instaladores y adjunta el portable."
Write-Host "Tambien se puede lanzar a mano desde la pestana Actions."
