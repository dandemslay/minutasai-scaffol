<#
.SYNOPSIS
  Prepara la cuenta de Azure Artifact Signing para MinutasAI.

.DESCRIPTION
  Crea los recursos que hacen falta para firmar los instaladores de Windows
  con Azure Artifact Signing:

    1. Registra el proveedor de recursos Microsoft.CodeSigning
    2. Crea el grupo de recursos y la cuenta de Artifact Signing
    3. Crea el perfil de certificado Public Trust

  La validacion de identidad (paso que da nombre legal a la organizacion en
  el certificado) NO se puede hacer por CLI: hay que pedirla en el portal de
  Azure. El script imprime el enlace y los datos que hacen falta.

.EXAMPLE
  ./scripts/setup-artifact-signing.ps1 -Region eastus -Account minutasaisigning -Profile minutasai
#>
param(
  # Region con soporte de Artifact Signing. El endpoint tiene que coincidir
  # con la region de la cuenta y del perfil.
  [ValidateSet(
    "brazilsouth", "centralus", "eastus", "japaneast", "koreacentral",
    "northcentralus", "northeurope", "polandcentral", "southcentralus",
    "switzerlandnorth", "westcentralus", "westeurope", "westus", "westus2", "westus3"
  )]
  [string]$Region = "eastus",

  [string]$Account = "minutasaisigning",
  [string]$Profile = "minutasai",
  [string]$ResourceGroup = "minutasai-signing"
)

$ErrorActionPreference = "Stop"

function Step($msg) {
  Write-Host ""
  Write-Host "==> $msg" -ForegroundColor Cyan
}

$endpoint = "https://$Region.codesigning.azure.net"

# --- 0. Requisitos ----------------------------------------------------------
if (-not (Get-Command az -ErrorAction SilentlyContinue)) {
  throw "No se encontro 'az'. Instala Azure CLI: https://aka.ms/azure-cli"
}
az account show --output none 2>$null
if ($LASTEXITCODE -ne 0) {
  throw "No hay sesion de Azure. Ejecuta 'az login' primero."
}

# Artifact Signing son recursos de suscripcion: sin una suscripcion no hay
# ni cuenta ni perfil de certificado.
$subscription = az account show --query "{id:id, name:name}" -o json 2>$null | ConvertFrom-Json
if (-not $subscription -or -not $subscription.id -or $subscription.name -like "N/A*") {
  Write-Host ""
  Write-Host "No hay una suscripcion de Azure asociada a la sesion." -ForegroundColor Yellow
  Write-Host "La cuenta que hay ahora es de nivel de tenant ($($subscription.name)), que no puede crear recursos de Artifact Signing." -ForegroundColor Yellow
  Write-Host ""
  Write-Host "Hace falta:"
  Write-Host "  1. Una suscripcion en el tenant de Infinite (az account list --all)"
  Write-Host "  2. 'az account set --subscription <id>' para seleccionarla"
  Write-Host "  3. El rol 'Owner' o 'Contributor' en ella"
  exit 1
}

# --- 1. Proveedor de recursos ------------------------------------------------
Step "Registrando Microsoft.CodeSigning (puede tardar un par de minutos)"
az provider register --namespace Microsoft.CodeSigning
$state = (az provider show --namespace Microsoft.CodeSigning --query registrationState -o tsv)
if ($state -ne "Registered") {
  Write-Host "El proveedor quedo en estado '$state'. Vuelve a ejecutar el script en un rato." -ForegroundColor Yellow
  exit 1
}

# --- 2. Extensión de la CLI --------------------------------------------------
Step "Instalando la extension artifact-signing"
az extension add --name artifact-signing --upgrade --yes 2>$null
if (-not (Get-Command az-artifact-signing -ErrorAction SilentlyContinue)) {
  az extension list --query "[?name=='artifact-signing']" -o tsv | Out-Null
}

# --- 3. Grupo de recursos y cuenta -------------------------------------------
Step "Creando el grupo de recursos $ResourceGroup en $Region"
az group create --name $ResourceGroup --location $Region --output none

Step "Creando la cuenta de Artifact Signing $Account"
$accountExists = az artifact-signing show -g $ResourceGroup -n $Account --query name -o tsv 2>$null
if (-not $accountExists) {
  az artifact-signing create -n $Account -l $Region -g $ResourceGroup --sku Basic --output none
} else {
  Write-Host "La cuenta ya existe."
}

# --- 4. Perfil de certificado -------------------------------------------------
# El perfil necesita el ID de una validacion de identidad, que solo se puede
# crear en el portal. Si ya hay una, se usa la que se indique.
$validationId = $env:ARTIFACT_SIGNING_IDENTITY_VALIDATION_ID
if (-not $validationId) {
  Write-Host ""
  Write-Host "FALTA LA VALIDACION DE IDENTIDAD." -ForegroundColor Yellow
  Write-Host ""
  Write-Host "Este paso se hace en el portal de Azure (no hay CLI para el alta):"
  Write-Host "  1. Portal: https://portal.azure.com/#view/Microsoft.CodeSigning"
  Write-Host "  2. Ve a 'Artifact Signing Accounts' > $Account > Identity validations"
  Write-Host "  3. 'New Identity' > Organization > Public > New organization validation"
  Write-Host "  4. Rellena los datos de Infinite Computer Solutions:"
  Write-Host "       Organization Name : Infinite Computer Solutions"
  Write-Host "       Website url        : https://infinite.com"
  Write-Host "       Primary Email      : el correo de un dominio de infinite.com"
  Write-Host "       Business Identifier: el numero de constitucion de la empresa"
  Write-Host "       Direccion          : la de Virginia o Illinois"
  Write-Host "  5. Microsoft valida la identidad en 1 a 30 dias habiles."
  Write-Host ""
  Write-Host "Cuando termine, copia el 'Identity validation Id' y ejecuta:"
  Write-Host "  `$env:ARTIFACT_SIGNING_IDENTITY_VALIDATION_ID = '<id>'"
  Write-Host "  ./scripts/setup-artifact-signing.ps1 -Region $Region -Account $Account -Profile $Profile"
  exit 0
}

Step "Creando el perfil de certificado $Profile (Public Trust)"
$profileExists = az artifact-signing certificate-profile show -g $ResourceGroup --account-name $Account -n $Profile --query name -o tsv 2>$null
if (-not $profileExists) {
  az artifact-signing certificate-profile create `
    -g $ResourceGroup --account-name $Account -n $Profile `
    --profile-type PublicTrust --identity-validation-id $validationId --output none
} else {
  Write-Host "El perfil ya existe."
}

# --- 5. Resumen ---------------------------------------------------------------
Write-Host ""
Write-Host "Listo. Falta la identidad que firma." -ForegroundColor Green
Write-Host ""
Write-Host "Crea una App Registration en Entra ID:"
Write-Host "  https://portal.azure.com/#view/Microsoft Entra ID > App registrations > New registration"
Write-Host "  - Name: minutasai-signing"
Write-Host "  - Supported account types: Single tenant (en el tenant de Infinite)"
Write-Host "  - Asigna el rol 'Artifact Signing Certificate Profile Signer'"
Write-Host "    sobre la cuenta de Artifact Signing $Account"
Write-Host "  - Client secret: guarda el valor"
Write-Host ""
Write-Host "Y configura estos secretos y variables de GitHub:"
Write-Host "  secrets: AZURE_CLIENT_ID, AZURE_TENANT_ID, AZURE_CLIENT_SECRET"
Write-Host "  variables: ARTIFACT_SIGNING_ENDPOINT = $endpoint"
Write-Host "            AZURE_ARTIFACT_SIGNING_ACCOUNT = $Account"
Write-Host "            AZURE_ARTIFACT_SIGNING_CERTIFICATE_PROFILE = $Profile"
Write-Host ""
Write-Host "El endpoint tiene que coincidir con la region: $endpoint"
